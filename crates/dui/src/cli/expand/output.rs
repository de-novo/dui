//! Owns writing an expanded model with its assets and reports, and the summary of the command.

use super::arguments::ExpandArguments;
use crate::{
    browserless_expand::{self, PreparedExpansion},
    cli::options::Failure,
    expand_font_assets::{self, FontMaterializeOutcome},
    expand_image_assets, expanded_json,
    ports::{Reply, failure},
    remote_resources,
};
use dui_expand::ExpandReport;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

/// What the browserless execution reported about the expanded component.
pub(super) struct ExecutionOutcome {
    pub(super) enabled: bool,
    pub(super) failure: Option<String>,
    pub(super) evidence: Option<Value>,
    pub(super) runtime_fonts: BTreeMap<String, Vec<u8>>,
}

impl ExecutionOutcome {
    fn label(&self, model: &mut Value) {
        if let Some(reason) = self.failure.as_deref() {
            browserless_expand::label_fallback(model, reason);
        } else if self.enabled {
            browserless_expand::label_success(model, self.evidence.as_ref());
        }
    }

    fn summary(&self, model: &Value) -> Value {
        if let Some(reason) = self.failure.as_deref() {
            return failed_execution_summary(reason, self.evidence.as_ref(), "static-labelled");
        }
        if !self.enabled {
            return json!({"status":"off"});
        }
        json!({
            "status": "executed",
            "evidence": self.evidence,
            "verification": browserless_expand::executed_verification(model),
        })
    }
}

pub(super) fn failed_execution_summary(
    reason: &str,
    evidence: Option<&Value>,
    fallback: &str,
) -> Value {
    let mut entry = json!({"status":"execution-failed","reason":reason,"fallback":fallback});
    if let Some(limit) = dui_render_browserless::budget::resource_limit_of(reason) {
        entry["resourceLimit"] = json!(limit);
    }
    if let Some(evidence) = evidence {
        entry["evidence"] = evidence.clone();
    }
    entry
}

/// An expansion in the form it is written in, from this run or from the cache.
pub(super) struct ExpansionOutput {
    model: expanded_json::Document,
    report: Value,
    /// The text of the CSS cascade report, when it was asked for.
    cascade: Option<Vec<u8>>,
    unknown_sheets: Option<u64>,
    /// The time of a frame and what is missing from it.
    frame: Option<Value>,
}

impl ExpansionOutput {
    pub(super) fn new(
        prepared: PreparedExpansion,
        arguments: &ExpandArguments<'_>,
    ) -> Result<Self, Failure> {
        let wants_cascade = arguments.cascade_report.is_some();
        match prepared {
            PreparedExpansion::Expanded(expanded) => {
                let expanded = *expanded;
                let cascade = &expanded.report.built_css_cascade;
                Ok(Self {
                    cascade: wants_cascade.then(|| pretty(cascade)).transpose()?,
                    unknown_sheets: cascade.unknown_sheet_count.map(|count| count as u64),
                    report: if arguments.omit_expansion_report {
                        Value::Null
                    } else {
                        serde_json::to_value(&expanded.report).map_err(output_error)?
                    },
                    model: expanded_json::Document::new(expanded.model).map_err(output_error)?,
                    frame: None,
                })
            }
            PreparedExpansion::Cached { model, report } => {
                let cascade = if wants_cascade {
                    let typed: ExpandReport =
                        serde_json::from_value(report.clone()).map_err(output_error)?;
                    Some(pretty(&typed.built_css_cascade)?)
                } else {
                    None
                };
                Ok(Self {
                    cascade,
                    unknown_sheets: report
                        .pointer("/builtCssCascade/unknownSheetCount")
                        .and_then(Value::as_u64),
                    report,
                    model: expanded_json::Document::cached(model),
                    frame: None,
                })
            }
        }
    }

    pub(super) fn at_moment(self, frame: Option<Value>) -> Self {
        Self { frame, ..self }
    }

    pub(super) fn write(
        self,
        component: &str,
        model_path: &Path,
        output: (Option<&Path>, &ExpandArguments<'_>),
        execution: &ExecutionOutcome,
    ) -> Reply {
        self.write_with(component, model_path, output, execution, write_pretty)
    }

    pub(super) fn write_with(
        mut self,
        component: &str,
        model_path: &Path,
        (out, arguments): (Option<&Path>, &ExpandArguments<'_>),
        execution: &ExecutionOutcome,
        publish: impl FnOnce(&Path, &expanded_json::Document) -> Result<(), Failure>,
    ) -> Reply {
        execution.label(&mut self.model.metadata);
        if let Some(out) = out {
            create_parent(out)?;
        }
        let images = expand_image_assets::materialize_output(&mut self.model, model_path, out);
        let mut fonts = FontMaterializeOutcome::default();
        let mut remote = 0;
        for model in self.model.models() {
            fonts += expand_font_assets::materialize_font_assets_with_runtime(
                model,
                model_path,
                out,
                &execution.runtime_fonts,
            );
            remote += remote_resources::materialize_remote_assets(model, out);
        }
        if let (Some(path), Some(cascade)) = (arguments.cascade_report, &self.cascade) {
            create_parent(path)?;
            fs::write(path, cascade).map_err(output_error)?;
        }
        let Some(out) = out else {
            let text = serde_json::to_string_pretty(&self.model).map_err(output_error)?;
            return Ok(json!({ "__rawStdout": text }));
        };
        publish(out, &self.model)?;
        let mut summary = json!({
            "status": "ok",
            "component": component,
            "output": out,
            "execution": execution.summary(&self.model.metadata),
            "materializedImages": {
                "linked": images.linked,
                "copied": images.copied,
                "bytes": images.bytes,
            },
            "materializedFonts": {
                "linked": fonts.linked,
                "copied": fonts.copied,
                "bytes": fonts.bytes,
            },
            "unknownSheetCount": self.unknown_sheets,
            "materializedRemoteResources": remote,
        });
        if !arguments.omit_expansion_report {
            summary["report"] = self.report;
        }
        if let Some(frame) = self.frame {
            summary["frame"] = frame;
        }
        Ok(summary)
    }
}

fn pretty(value: &impl Serialize) -> Result<Vec<u8>, Failure> {
    serde_json::to_vec_pretty(value).map_err(output_error)
}

fn write_pretty(path: &Path, model: &impl Serialize) -> Result<(), Failure> {
    let file = fs::File::create(path).map_err(output_error)?;
    let mut writer = BufWriter::with_capacity(128 * 1024, file);
    serde_json::to_writer_pretty(&mut writer, model).map_err(output_error)?;
    writer.flush().map_err(output_error)
}

fn create_parent(path: &Path) -> Result<(), Failure> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::create_dir_all(parent).map_err(output_error)
        }
        _ => Ok(()),
    }
}

fn output_error(error: impl std::fmt::Display) -> Failure {
    failure(3, &error.to_string())
}

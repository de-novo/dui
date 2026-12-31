//! Owns the first execution of a plan, before layout answers any geometry read.

use super::{
    super::{
        execution_dependencies::collect_execution_dependency_files,
        html_scripts::module_script_evidence_from_html,
        probe_context::{ProbeContext, ProbeFailure},
        rectangle_retry::{live_rectangles_confirmed, live_size_reads, retry_document_rectangles},
        request::PrepareModelRequest,
        runtime_fonts,
        runtime_rounds::execute_context_with_runtime_resources,
    },
    plan::ExecutionPlan,
};
use crate::archive_text::FontSession;
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::Value;
use std::collections::BTreeSet;

/// The latest execution: its report, its model and the built files read so far.
pub(super) struct ExecutedRun {
    pub(super) output: Value,
    pub(super) model: SourceModel,
    pub(super) files: BTreeSet<String>,
}

impl ExecutedRun {
    pub(super) fn new(output: Value, model: SourceModel, mut files: BTreeSet<String>) -> Self {
        collect_execution_dependency_files(&output, &mut files);
        Self {
            output,
            model,
            files,
        }
    }

    /// Gives the model of the run before.
    pub(super) fn replace(&mut self, output: Value, model: SourceModel) -> SourceModel {
        collect_execution_dependency_files(&output, &mut self.files);
        self.output = output;
        std::mem::replace(&mut self.model, model)
    }
}

/// Geometry a document needed to boot at all. Its later runs must confirm it.
#[derive(Default)]
pub(super) struct RecoveredReads {
    pub(super) rectangles: BTreeSet<String>,
    pub(super) sizes: Vec<(String, String)>,
}

impl RecoveredReads {
    /// An open page goes on asking, so only a page that ended has exactly these reads.
    pub(super) fn confirmed_by(&self, output: &Value, stays_open: bool) -> bool {
        let sizes = || {
            let now = live_size_reads(output);
            now.is_some_and(|now| {
                if stays_open {
                    self.sizes.iter().all(|size| now.contains(size))
                } else {
                    now == self.sizes
                }
            })
        };
        self.rectangles.is_empty()
            || (live_rectangles_confirmed(output, &self.rectangles)
                && (self.sizes.is_empty() || sizes()))
    }
}

/// The first execution that proved the screen, with what later runs of it need.
pub(super) struct FirstRun {
    pub(super) active: ProbeContext,
    pub(super) output: Value,
    pub(super) model: SourceModel,
    pub(super) recovered: RecoveredReads,
}

/// The files the document names before anything runs.
pub(super) fn document_files(context: &ProbeContext) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    files.extend(context.module.clone());
    if let Some((modules, _)) = module_script_evidence_from_html(&context.html) {
        files.extend(modules);
    }
    files.insert(context.html.to_string_lossy().into_owned());
    if let Some(bootstrap) = context.bootstrap_js.as_ref() {
        files.insert(bootstrap.to_string_lossy().into_owned());
    }
    files
}

/// `options` as the layout of an executed document reads them.
pub(super) fn layout_options(
    options: &dui_expand::ExpandOptions,
    context: &ProbeContext,
    color_scheme: sm::ColorScheme,
) -> dui_expand::ExpandOptions {
    let mut options = options.clone();
    options.settled_execution = true;
    if let Some(viewport) = &mut options.viewport {
        viewport.media.screen_size = Some((context.width, context.height));
        viewport.media.prefers_color_scheme = Some(color_scheme);
    }
    options
}

/// Runs the plan in `context`, its own or one derived from it, until its routing, session and
/// resources are answered. A boot that failed on a missing rectangle runs again with rectangles
/// measured from its own document.
pub(super) fn execute_first(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    context: &ProbeContext,
) -> Result<FirstRun, ProbeFailure> {
    let mut recovered = RecoveredReads::default();
    let (mut active, output, executed) = execute_context_with_runtime_resources(
        context,
        model,
        request.component,
        request.inputs,
        plan.input_provenance,
        plan.detect_hash_routing,
        |failure| {
            let options = layout_options(request.expand_options?, context, plan.color_scheme);
            let mut fonts = FontSession::executing(request.model_path);
            if let Some(output) = failure.output.as_ref() {
                fonts.set_runtime_fonts(runtime_fonts::blobs(output));
            }
            let (output, converted, rectangles) = retry_document_rectangles(
                context,
                model,
                request.component,
                plan.input_provenance,
                &options,
                &mut fonts,
                failure.output.as_mut()?,
            )?;
            recovered = RecoveredReads {
                sizes: live_size_reads(&output)?,
                rectangles,
            };
            Some((output, converted))
        },
    )?;
    if active.served {
        // The other runs for the same picture are compared with this one.
        active.fixed_now = output["determinism"]["fixedNow"].as_i64();
    }
    Ok(FirstRun {
        active,
        output,
        model: executed,
        recovered,
    })
}

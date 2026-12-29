//! The runs of an explored path measure each control check in the document of that moment.
//! Nothing is carried from one path to another. The page itself gets no answer from this: a
//! path whose page reads its layout begins again without it.
use super::super::super::action_replay::{BINDING, exploring};
use super::super::{FirstRun, ProbeFailure, execute_first};
use super::{ExecutionPlan, KeptAnswers, PrepareModelRequest, StartingAnswers, layout_options};
use dui_core::source_model::SourceModel;
use dui_render_browserless::budget::resource_limit_of;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    sync::{Arc, atomic::Ordering},
};

pub(in super::super) fn first_candidate_run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Result<FirstRun, ProbeFailure> {
    let search = request.options.measure_targets.as_ref();
    if let Some(search) = search.filter(|search| search.load(Ordering::Relaxed))
        && let Some(start) = StartingAnswers::measuring_targets(request, plan)
    {
        let mut context = plan.context.clone();
        context.starting_answers = Some(start);
        context.state[BINDING]["measureTargets"] = json!(true);
        match execute_first(model, request, plan, &context) {
            Ok(mut run)
                if run.output["metrics"]["archiveDestination"].is_null()
                    && run.recovered.rectangles.is_empty()
                    && !page_reads_layout(&run.output) =>
            {
                if run.output["measurementReads"]["count"] == 0 {
                    // It came to what a run without layout does.
                    run.active.starting_answers = None;
                }
                return Ok(run);
            }
            Err(failure)
                if resource_limit_of(&failure.reason).is_some()
                    || (failure.output.as_ref()).is_some_and(|it| !page_reads_layout(it)) =>
            {
                return Err(failure);
            }
            Ok(_) | Err(_) => {}
        }
        // The other paths of the search most likely run the same scripts.
        search.store(false, Ordering::Relaxed);
    }
    execute_first(model, request, plan, &plan.context)
}

/// Whether anyone but the host asked for layout, as far as the report tells.
fn page_reads_layout(output: &Value) -> bool {
    let evidence = &output["measurementReads"];
    let only_targets = evidence["truncated"] == 0
        && evidence["reads"].as_array().is_some_and(|rows| {
            evidence["count"] == rows.len()
                && rows
                    .iter()
                    .all(|row| row["replayProbe"] == true && row["api"] == "getBoundingClientRect")
        });
    !only_targets
}

/// Whether each target got the layout of its own document.
pub(in super::super) fn targets_are_measured(reads: &Value) -> bool {
    let mut rows = reads["reads"].as_array().into_iter().flatten();
    rows.all(|read| read["status"] == "known" && read["readTime"] == true)
}

impl StartingAnswers {
    fn measuring_targets(
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
    ) -> Option<Arc<Self>> {
        let context = &plan.context;
        if context.redirect.is_some() || context.served || !exploring(&context.state) {
            return None;
        }
        Some(Arc::new(Self {
            kept: KeptAnswers {
                measurements: json!({"boxes": {}, "lookups": [], "compactFeedback": true}),
                reply_paths: BTreeSet::new(),
            },
            options: layout_options(request.expand_options?, context, plan.color_scheme),
            model_path: request.model_path.to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{page_reads_layout, targets_are_measured};
    use serde_json::{Value, json};

    fn output(reads: &[Value]) -> Value {
        json!({"measurementReads": {"count": reads.len(), "truncated": 0, "reads": reads}})
    }

    fn check() -> Value {
        json!({"api": "getBoundingClientRect", "replayProbe": true, "status": "known",
            "readTime": true})
    }

    #[test]
    fn a_read_of_the_page_is_no_check_of_the_host() {
        assert!(!page_reads_layout(&output(&[])));
        assert!(!page_reads_layout(&output(&[check()])));
        for (part, other) in [
            ("replayProbe", Value::Null),
            ("api", json!("ResizeObserver")),
        ] {
            let mut read = check();
            read[part] = other;
            assert!(page_reads_layout(&output(&[check(), read])), "{part}");
        }
        // A list that was cut off, or that is missing, says nothing about the page.
        for (part, other) in [("truncated", 1), ("count", 2)] {
            let mut cut = output(&[check()]);
            cut["measurementReads"][part] = json!(other);
            assert!(page_reads_layout(&cut), "{part}");
        }
        assert!(page_reads_layout(&json!({})));
    }

    #[test]
    fn one_run_does_only_when_every_target_was_measured_at_its_moment() {
        let measured = |reads: &[Value]| targets_are_measured(&output(reads)["measurementReads"]);
        assert!(measured(&[check()]));
        for (part, other) in [("status", json!("unknown")), ("readTime", Value::Null)] {
            let mut read = check();
            read[part] = other;
            assert!(!measured(&[check(), read]), "{part}");
        }
    }
}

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
    let Some(search) = search.filter(|_| {
        let context = &plan.context;
        context.redirect.is_none() && !context.served && exploring(&context.state)
    }) else {
        return execute_first(model, request, plan, &plan.context);
    };
    // Also a path that begins again measures its targets this way, in its later runs. All paths
    // of a search have to, because each one is compared with the visits of the one before it.
    let mut context = plan.context.clone();
    context.state[BINDING]["measureTargets"] = json!(true);
    if search.load(Ordering::Relaxed)
        && let Some(start) = StartingAnswers::measuring_targets(request, plan)
    {
        let mut measured = context.clone();
        measured.starting_answers = Some(start);
        match execute_first(model, request, plan, &measured) {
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
    execute_first(model, request, plan, &context)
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

/// Whether another run would tell the targets nothing new: each one got the layout of its own
/// document, or has no box in `now`, the boxes of the last one, either.
pub(in super::super) fn targets_are_measured(reads: &Value, now: &Value) -> bool {
    let mut rows = reads["reads"].as_array().into_iter().flatten();
    rows.all(|read| {
        if read["status"] == "known" {
            return read["readTime"] == true;
        }
        let stayed = read.get("settledXpath").is_none();
        let place = if stayed {
            &read["xpath"]
        } else {
            &read["settledXpath"]
        };
        place.as_str().is_none_or(|path| now[path].is_null())
    })
}

impl StartingAnswers {
    fn measuring_targets(
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
    ) -> Option<Arc<Self>> {
        Some(Arc::new(Self {
            kept: KeptAnswers {
                dui: env!("DUI_VERSION").to_owned(),
                measurements: json!({"boxes": {}, "lookups": [], "compactFeedback": true}),
                reply_paths: BTreeSet::new(),
            },
            options: layout_options(request.expand_options?, &plan.context, plan.color_scheme),
            model_path: request.model_path.to_owned(),
            replies: Default::default(),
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
        let now = json!({"/html[1]/p[1]": {"x": 0.0}});
        let measured =
            |reads: &[Value]| targets_are_measured(&output(reads)["measurementReads"], &now);
        let mut read = check();
        read["xpath"] = json!("/html[1]/p[1]");
        assert!(measured(&[check(), read.clone()]));
        read["readTime"] = Value::Null;
        assert!(!measured(&[check(), read.clone()]));
        read["status"] = json!("unknown");
        assert!(!measured(&[check(), read.clone()]));
        // Nobody knows more about an element that has no box, or that is gone.
        read["settledXpath"] = Value::Null;
        assert!(measured(&[check(), read.clone()]));
        read["settledXpath"] = json!("/html[1]/p[1]");
        assert!(!measured(&[check(), read.clone()]));
        read["settledXpath"] = json!("/html[1]/p[2]");
        assert!(measured(&[check(), read]));
    }
}

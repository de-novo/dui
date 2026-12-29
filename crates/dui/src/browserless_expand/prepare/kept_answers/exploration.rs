//! The first run of an explored path measures each control check in the document of that moment.
//! Nothing is carried from one path to another. A run that needs any other answer begins again.
use super::super::{FirstRun, ProbeFailure, execute_first};
use super::{ExecutionPlan, KeptAnswers, PrepareModelRequest, StartingAnswers, layout_options};
use dui_core::source_model::SourceModel;
use dui_render_browserless::budget::resource_limit_of;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

pub(in super::super) fn first_candidate_run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Result<FirstRun, ProbeFailure> {
    if let Some(answers) = StartingAnswers::measuring_targets(request, plan) {
        let mut context = plan.context.clone();
        context.starting_answers = Some(answers);
        match execute_first(model, request, plan, &context) {
            Ok(mut run)
                if run.output["metrics"]["archiveDestination"].is_null()
                    && run.recovered.rectangles.is_empty() =>
            {
                if asks_nothing(&run.output) {
                    // It came to what a run without layout does.
                    run.active.starting_answers = None;
                    return Ok(run);
                }
                if only_measured_targets(&run.output) {
                    return Ok(run);
                }
            }
            Err(failure) if resource_limit_of(&failure.reason).is_some() => return Err(failure),
            Ok(_) | Err(_) => {}
        }
    }
    execute_first(model, request, plan, &plan.context)
}

fn asks_nothing(output: &Value) -> bool {
    let evidence = &output["measurementReads"];
    evidence["count"] == 0 && evidence["truncated"] == 0
}

/// Whether the host alone asked for layout, and each time got that of the current document.
fn only_measured_targets(output: &Value) -> bool {
    let evidence = &output["measurementReads"];
    evidence["truncated"] == 0
        && evidence["reads"].as_array().is_some_and(|rows| {
            !rows.is_empty()
                && evidence["count"] == rows.len()
                && rows.iter().all(|row| {
                    row["replayProbe"] == true
                        && row["api"] == "getBoundingClientRect"
                        && row["status"] == "known"
                        && row["readTime"] == true
                })
        })
}

impl StartingAnswers {
    fn measuring_targets(
        request: &PrepareModelRequest<'_>,
        plan: &ExecutionPlan,
    ) -> Option<Arc<Self>> {
        if !request.options.measure_targets
            || plan.context.redirect.is_some()
            || plan.context.served
            || !super::super::super::action_replay::exploring(&plan.context.state)
        {
            return None;
        }
        Some(Arc::new(Self {
            kept: KeptAnswers {
                measurements: json!({"boxes": {}, "lookups": []}),
                reply_paths: BTreeSet::new(),
            },
            options: layout_options(request.expand_options?, &plan.context, plan.color_scheme),
            model_path: request.model_path.to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{asks_nothing, only_measured_targets};
    use serde_json::{Value, json};

    fn output(reads: &[Value]) -> Value {
        json!({"measurementReads": {"count": reads.len(), "truncated": 0, "reads": reads}})
    }

    #[test]
    fn a_first_run_counts_only_when_the_host_measured_every_target() {
        let check = json!({"api": "getBoundingClientRect", "replayProbe": true,
            "status": "known", "readTime": true});
        assert!(only_measured_targets(&output(&[check.clone()])));
        for (part, other) in [
            ("status", json!("unknown")),
            ("readTime", Value::Null),
            ("replayProbe", Value::Null),
            ("api", json!("clientWidth")),
        ] {
            let mut read = check.clone();
            read[part] = other;
            assert!(
                !only_measured_targets(&output(&[check.clone(), read])),
                "{part}"
            );
        }
        for (part, other) in [("truncated", 1), ("count", 2)] {
            let mut cut = output(std::slice::from_ref(&check));
            cut["measurementReads"][part] = json!(other);
            assert!(!only_measured_targets(&cut), "{part}");
        }
        assert!(asks_nothing(&output(&[])));
        assert!(!asks_nothing(&output(&[check])));
        assert!(!only_measured_targets(&output(&[])));
        assert!(!asks_nothing(&json!({})));
    }
}

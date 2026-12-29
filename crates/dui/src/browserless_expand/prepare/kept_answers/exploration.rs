//! One search may start a candidate with the seed's target geometry. No application
//! reads, session, page, or decision about which actions are available is reused.
use super::super::{FirstRun, ProbeFailure, execute_first};
use super::{ExecutionPlan, KeptAnswers, PrepareModelRequest, StartingAnswers, layout_options};
use dui_core::source_model::SourceModel;
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

pub(in super::super) fn first_candidate_run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
) -> Result<FirstRun, ProbeFailure> {
    if let Some(answers) = StartingAnswers::seed(request, plan) {
        let mut context = plan.context.clone();
        context.starting_answers = Some(answers);
        let run = match execute_first(model, request, plan, &context) {
            Ok(run) => run,
            // A script can fail on its first geometry read. Check it without the
            // hint, but never retry a resource limit, cancellation or lost worker.
            Err(error)
                if dui_render_browserless::budget::resource_limit_of(&error.reason).is_none()
                    && error.output.as_ref().is_some_and(|output| {
                        output["measurementReads"]["count"]
                            .as_u64()
                            .is_some_and(|count| count > 0)
                            && !only_targets(output)
                    }) =>
            {
                return execute_first(model, request, plan, &plan.context);
            }
            Err(error) => return Err(error),
        };
        if only_targets(&run.output)
            && run.output["metrics"]["archiveDestination"].is_null()
            && run.recovered.rectangles.is_empty()
        {
            return Ok(run);
        }
    }
    execute_first(model, request, plan, &plan.context)
}

pub(in super::super) fn only_targets(output: &Value) -> bool {
    let evidence = &output["measurementReads"];
    evidence["truncated"] == 0
        && evidence["reads"].as_array().is_some_and(|rows| {
            !rows.is_empty()
                && evidence["count"] == rows.len()
                && rows
                    .iter()
                    .all(|row| row["replayProbe"] == true && row["api"] == "getBoundingClientRect")
        })
}

impl KeptAnswers {
    pub(in super::super) fn targets(&self) -> Option<Value> {
        self.reply_paths
            .is_empty()
            .then(|| self.measurements.clone())
    }
}

impl StartingAnswers {
    fn seed(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<Arc<Self>> {
        if plan.context.redirect.is_some() || request.options.exploration.as_ref()?.is_empty() {
            return None;
        }
        let measurements = request.options.exploration_boxes.as_ref()?.get()?.clone();
        Some(Arc::new(Self {
            kept: KeptAnswers {
                measurements,
                reply_paths: BTreeSet::new(),
            },
            options: layout_options(request.expand_options?, &plan.context, plan.color_scheme),
            model_path: request.model_path.to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::only_targets;
    use serde_json::json;

    #[test]
    fn require_a_complete_list_of_host_target_reads() {
        let probe = json!({"api":"getBoundingClientRect","replayProbe":true});
        let mut output = json!({"measurementReads":{"count":1,"truncated":0,"reads":[probe]}});
        assert!(only_targets(&output));
        output["measurementReads"]["truncated"] = json!(1);
        assert!(!only_targets(&output));
        output["measurementReads"]["truncated"] = json!(0);
        output["measurementReads"]["count"] = json!(2);
        assert!(!only_targets(&output));
        output["measurementReads"]["reads"] = json!([probe,{"api":"getBoundingClientRect"}]);
        assert!(!only_targets(&output));
    }
}

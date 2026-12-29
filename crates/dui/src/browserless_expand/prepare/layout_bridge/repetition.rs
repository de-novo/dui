//! Owns running a static document that its scripts changed a second time with the same input.

use super::{
    super::{
        super::{measurement_reads::measurement_read_evidence, step_times::Step},
        second_run,
    },
    BridgeStop, ExecutedRun, LayoutBridge, internal,
};
use dui_core::source_model::Diagnostic;
use dui_expand::ExpandedModel;
use serde_json::Value;
use std::{fs, path::Path, thread, time::Instant};

type Rounds = Result<Option<ExpandedModel>, BridgeStop>;

impl LayoutBridge<'_> {
    /// The rounds of `run`, and the second run where it was made beside them. That is possible for
    /// a page that asks nothing of its layout, because its first run is its last one.
    pub(super) fn rounds_and_second_run(
        &mut self,
        run: &mut ExecutedRun,
        feedback_path: &Path,
    ) -> (Rounds, Option<Result<Value, String>>) {
        let asks_nothing = || measurement_read_evidence(&run.output)["count"] == 0;
        if self.stays_open
            || self.start.is_some()
            || !second_run::is_needed(&run.output)
            || !asks_nothing()
        {
            return (self.rounds(run, feedback_path), None);
        }
        let (context, source, component) = (self.context, self.source, self.component);
        let provenance = self.input_provenance;
        thread::scope(|scope| {
            let second =
                scope.spawn(move || second_run::unmeasured(context, source, component, provenance));
            let rounds = self.rounds(run, feedback_path);
            let since = Instant::now();
            let second = second
                .join()
                .unwrap_or_else(|_| Err("execution-crashed: the second run".to_owned()));
            self.times.add(Step::SecondRun, since);
            (rounds, Some(second))
        })
    }

    /// Compares `run` with a second one. `made` is that run where there is one already.
    pub(super) fn check_repetition(
        &mut self,
        run: &mut ExecutedRun,
        made: Option<Result<Value, String>>,
        feedback_path: &Path,
    ) -> Result<Option<Diagnostic>, BridgeStop> {
        if self.stays_open || !second_run::is_needed(&run.output) {
            return Ok(None);
        }
        let since = Instant::now();
        let second = match (made, &self.known.given, &self.start) {
            (Some(second), _, _) => second,
            (None, None, _) => second_run::unmeasured(
                self.context,
                self.source,
                self.component,
                self.input_provenance,
            ),
            (None, Some(_), Some(seed))
                if super::super::super::action_replay::exploring(&self.context.state) =>
            {
                seed.execute(
                    self.context,
                    self.source,
                    self.component,
                    self.input_provenance,
                )
                .map(|(output, _)| output)
                .map_err(|failure| failure.reason)
            }
            (None, Some(given), _) => {
                let bytes = serde_json::to_vec(given).map_err(internal)?;
                fs::write(feedback_path, bytes).map_err(internal)?;
                let routes = self.snapshot_routes(run);
                let paths = self.given_paths.clone();
                self.replay(&routes, feedback_path.to_owned(), &paths)
                    .map(|(output, _)| output)
                    .map_err(|failure| failure.reason)
            }
        };
        self.times.add(Step::SecondRun, since);
        Ok(second_run::compare(&mut run.output, second))
    }
}

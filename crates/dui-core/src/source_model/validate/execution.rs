//! Checks the times and the determinism evidence of an executed document.

use super::check::Check;
use crate::source_model::execution::{
    ExecutedDocument, ExecutionDeterminismEvidence, ExecutionTimeEvidence, ExecutionTimeState,
};

impl Check<'_> {
    pub(super) fn executed_document(&mut self, document: &ExecutedDocument) {
        self.remote_resources(
            &document.remote_resources,
            "/executedDocument/remoteResources",
        );
        if let Some(replay) = document.replay.as_ref()
            && let Err(reason) = replay.validate()
        {
            self.error("/executedDocument/replay", reason);
        }
        if let Some(time) = document.time.as_ref() {
            self.execution_time(time);
        }
        if let Some(determinism) = document.determinism.as_ref() {
            self.determinism(determinism);
        }
    }

    fn execution_time(&mut self, time: &ExecutionTimeEvidence) {
        let pointer = "/executedDocument/time";
        if time.max_states == 0 || time.horizon_ms == 0 {
            self.error(pointer, "time-state bounds must be positive");
        }
        if time.offered.len() as u64 > time.max_states {
            self.error(
                format!("{pointer}/offered"),
                "must not exceed the declared state-count bound",
            );
        }
        if let Some(selection) = time.selection.as_ref() {
            self.time_state(selection, format!("{pointer}/selection"));
        }
        let mut previous = None;
        for (index, state) in time.offered.iter().enumerate() {
            self.time_state(state, format!("{pointer}/offered/{index}"));
            if let Some(previous) = previous
                && state.time_ms < previous
            {
                self.error(
                    format!("{pointer}/offered/{index}/timeMs"),
                    "offered states must be ordered by virtual time",
                );
            }
            previous = Some(state.time_ms);
        }
    }

    fn time_state(&mut self, state: &ExecutionTimeState, at: String) {
        self.non_empty(at.clone(), &state.id);
        if !matches!(state.kind.as_str(), "settle" | "time") {
            self.error(at.clone(), "kind must be settle or time");
        }
        if !state.provenance.starts_with("time:") {
            self.error(at, "provenance must start with time:");
        }
    }

    fn determinism(&mut self, determinism: &ExecutionDeterminismEvidence) {
        let pointer = "/executedDocument/determinism";
        if determinism.schema_version == 0 {
            self.error(
                format!("{pointer}/schemaVersion"),
                "determinism schema version must be positive",
            );
        }
        self.non_empty(format!("{pointer}/locale"), &determinism.locale);
        self.non_empty(format!("{pointer}/timezone"), &determinism.timezone);
        for (index, operation) in determinism.unseeded.iter().enumerate() {
            self.non_empty(format!("{pointer}/unseeded/{index}"), operation);
        }
    }
}

//! Bounded breadth-first search from the end of an explicit replay.
//! The caller restores the same entry and re-executes the prefix for each choice.
use dui_core::{
    action_replay::MAX_STEPS as MAX_ACTIONS,
    state_machine::recorded::{Action, Trace, choices},
};
use std::{collections::VecDeque, time::Duration};

pub const MAX_RUNS: usize = dui_core::state_machine::recorded::MAX_PATHS;
pub const MAX_STEPS: usize = 256;
const MAX_TRACE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy)]
pub struct Limits {
    /// Additional actions after the explicit prefix.
    pub depth: usize,
    /// Includes the initial execution and unsuccessful attempts.
    pub runs: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { depth: 4, runs: 12 }
    }
}

impl Limits {
    pub fn validate(self) -> Result<(), &'static str> {
        if !(1..=MAX_ACTIONS).contains(&self.depth) || !(1..=MAX_RUNS).contains(&self.runs) {
            return Err("expected exploration depth 1..16 and run count 1..64");
        }
        Ok(())
    }
}

mod variants;
use variants::Trial;
pub use variants::{MAX_SAMPLES, Sample, SampleGap, explore_variants, same_sample_plan};

pub struct Run<T> {
    /// Independent sample runs never share an action fork with the control.
    pub sample: Option<Sample>,
    pub parent: Option<usize>,
    pub trace: Trace,
    /// Opaque evidence about this path supplied by the caller.
    pub provenance: T,
}

pub struct Branch {
    pub run: usize,
    pub action: Action,
    pub reason: &'static str,
}

pub struct Exploration<T> {
    pub runs: Vec<Run<T>>,
    pub skipped_samples: Vec<SampleGap>,
    /// No worker event was requested for these choices.
    pub unvisited: Vec<Branch>,
    /// Failed or inconsistent fresh executions, never projected as successful edges.
    pub failed: Vec<Branch>,
    pub attempts: usize,
    pub steps: usize,
    pub trace_bytes: usize,
}

pub enum Attempt<T> {
    Observed(Trace, T),
    Failed,
    Unverified,
    /// The search deadline interrupted this attempt, including its repeat.
    TimeLimit,
}

fn size(trace: &Trace) -> Result<usize, &'static str> {
    trace.validate()?;
    serde_json::to_vec(trace)
        .map(|b| b.len())
        .map_err(|_| "cannot measure replay")
}

impl<T> Exploration<T> {
    fn schedule(&mut self, queue: &mut VecDeque<Trial>, limits: Limits) {
        let index = self.runs.len() - 1;
        let trace = &self.runs[index].trace;
        let steps = trace.steps().len();
        // Disabled actions preserve the current visit. A missing target ends the plan.
        if !trace.can_continue() {
            return;
        }
        let Some(page) = trace.pages.last() else {
            return;
        };
        let stop = if steps >= MAX_ACTIONS {
            Some("action-limit")
        } else if steps - self.runs[0].trace.steps().len() >= limits.depth {
            Some("depth-limit")
        } else {
            None
        };
        for choice in choices(page) {
            if let Some(reason) = choice.blocked.or(stop) {
                self.unvisited.push(Branch {
                    run: index,
                    action: choice.action,
                    reason,
                });
            } else {
                queue.push_back(Trial::Action {
                    run: index,
                    action: choice.action,
                });
            }
        }
    }
}

/// The host may abort the entire search (e.g. cancellation or a stale build).
/// The time budget is checked before each attempt and passed down to the worker.
pub fn explore<T>(
    (seed, provenance): (Trace, T),
    limits: Limits,
    remaining: impl FnMut() -> Result<Duration, &'static str>,
    mut execute: impl FnMut(&Trace, &Action, Duration) -> Result<Attempt<T>, &'static str>,
) -> Result<Exploration<T>, &'static str> {
    explore_variants(
        (seed, provenance),
        limits,
        remaining,
        |_| &[],
        |run, action, _, left| execute(&run.trace, action.ok_or("unexpected sample")?, left),
    )
}

mod reuse;
pub use reuse::Retained;

#[cfg(test)]
mod tests;

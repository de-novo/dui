//! Bounded breadth-first search from the end of an explicit replay.
//! The caller restores the same entry and re-executes the prefix for each choice.
use dui_core::{
    action_replay::MAX_STEPS as MAX_ACTIONS,
    state_machine::recorded::{Action, Trace, choices},
};
use std::{collections::VecDeque, time::Duration};

pub const MAX_RUNS: usize = 64;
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

pub struct Run<T> {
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
    fn schedule(&mut self, queue: &mut VecDeque<(usize, Action)>, limits: Limits) {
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
                queue.push_back((index, choice.action));
            }
        }
    }
}

/// The host may abort the entire search (e.g. cancellation or a stale build).
/// The time budget is checked before each attempt and passed down to the worker.
pub fn explore<T>(
    (seed, provenance): (Trace, T),
    limits: Limits,
    mut remaining: impl FnMut() -> Result<Duration, &'static str>,
    mut execute: impl FnMut(&Trace, &Action, Duration) -> Result<Attempt<T>, &'static str>,
) -> Result<Exploration<T>, &'static str> {
    limits.validate()?;
    let trace_bytes = size(&seed)?;
    if trace_bytes > MAX_TRACE_BYTES {
        return Err("initial replay exceeds the exploration memory budget");
    }
    let mut result = Exploration {
        attempts: 1,
        steps: seed.steps().len(),
        trace_bytes,
        runs: vec![Run {
            parent: None,
            trace: seed,
            provenance,
        }],
        failed: Vec::new(),
        unvisited: Vec::new(),
    };
    let mut queue = VecDeque::new();
    result.schedule(&mut queue, limits);
    let mut stopped = None;
    while let Some((run, action)) = queue.pop_front() {
        let left = remaining()?;
        let parent = &result.runs[run].trace;
        let cost = parent.steps().len() + 1;
        let limit = if result.attempts >= limits.runs {
            Some("run-limit")
        } else if result.steps + cost > MAX_STEPS {
            Some("step-limit")
        } else if left.is_zero() {
            Some("time-limit")
        } else {
            None
        };
        if let Some(reason) = stopped.or(limit) {
            result.unvisited.push(Branch {
                run,
                action,
                reason,
            });
            continue;
        }
        result.attempts += 1;
        result.steps += cost;
        let reason = match execute(parent, &action, left)? {
            Attempt::TimeLimit => {
                stopped = Some("time-limit");
                "time-limit"
            }
            Attempt::Failed => "execution-failed",
            Attempt::Unverified => "unverified-repeat",
            Attempt::Observed(trace, _) if !trace.extends(parent, &action) => "prefix-mismatch",
            Attempt::Observed(trace, provenance) => {
                let bytes = size(&trace)?;
                if result.trace_bytes + bytes <= MAX_TRACE_BYTES {
                    result.trace_bytes += bytes;
                    result.runs.push(Run {
                        parent: Some(run),
                        trace,
                        provenance,
                    });
                    result.schedule(&mut queue, limits);
                    continue;
                }
                stopped = Some("memory-limit");
                "memory-limit"
            }
        };
        result.failed.push(Branch {
            run,
            action,
            reason,
        });
    }
    Ok(result)
}

mod reuse;
pub use reuse::Retained;

#[cfg(test)]
mod tests;

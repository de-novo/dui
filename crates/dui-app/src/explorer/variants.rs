//! Re-run the observed prefix under each applicable synthetic input at most
//! once. Sample selection is a new initial condition, never a user action.
use super::{
    Action, Attempt, Branch, Duration, Exploration, Limits, MAX_STEPS, MAX_TRACE_BYTES, Run, Trace,
    VecDeque, size,
};
use std::collections::BTreeSet;

pub const MAX_SAMPLES: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sample {
    pub index: usize,
    pub observed_in: usize,
}

pub struct SampleGap {
    pub sample: Sample,
    pub reason: &'static str,
    pub attempted: bool,
}

pub(super) enum Trial {
    Action { run: usize, action: Action },
    Sample(Sample),
}

impl<T> Exploration<T> {
    fn enqueue(
        &mut self,
        queue: &mut VecDeque<Trial>,
        limits: Limits,
        seen: &mut BTreeSet<usize>,
        observed: &impl Fn(&T) -> &[usize],
    ) -> Result<(), &'static str> {
        let current = self.runs.last().ok_or("missing seed")?;
        if current.sample.is_none() {
            let mut pending = Vec::new();
            for &index in observed(&current.provenance) {
                if index >= MAX_SAMPLES {
                    return Err("invalid input sample index");
                }
                if seen.insert(index) {
                    pending.push(Trial::Sample(Sample {
                        index,
                        observed_in: self.runs.len() - 1,
                    }));
                }
            }
            // Run the new conditions in declaration order before going deeper.
            for item in pending.into_iter().rev() {
                queue.push_front(item);
            }
        }
        self.schedule(queue, limits);
        Ok(())
    }

    fn gap(&mut self, item: Trial, reason: &'static str, attempted: bool) {
        match item {
            Trial::Action { run, action } => {
                let list = if attempted {
                    &mut self.failed
                } else {
                    &mut self.unvisited
                };
                list.push(Branch {
                    run,
                    action,
                    reason,
                });
            }
            Trial::Sample(sample) => self.skipped_samples.push(SampleGap {
                sample,
                reason,
                attempted,
            }),
        }
    }
}

/// A sample restarts the control's actions and initial state. Their
/// outcomes, pages and available next actions can differ.
pub fn same_sample_plan(control: &Trace, sample: &Trace) -> bool {
    control.steps().len() == sample.steps().len()
        && control
            .steps()
            .iter()
            .zip(sample.steps())
            .all(|(left, right)| {
                Action::from(left) == Action::from(right) && left.sample_id == right.sample_id
            })
        && control.replay.as_ref().map(|r| (&r.id, &r.initial_state))
            == sample.replay.as_ref().map(|r| (&r.id, &r.initial_state))
}

/// The adapter provides matched declaration indices. Re-executing a sample
/// consumes runs, steps, memory and time from the same budget as any branch.
pub fn explore_variants<T>(
    (seed, provenance): (Trace, T),
    limits: Limits,
    mut remaining: impl FnMut() -> Result<Duration, &'static str>,
    observed: impl Fn(&T) -> &[usize],
    mut execute: impl FnMut(
        &Run<T>,
        Option<&Action>,
        Option<Sample>,
        Duration,
    ) -> Result<Attempt<T>, &'static str>,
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
            sample: None,
            parent: None,
            trace: seed,
            provenance,
        }],
        failed: Vec::new(),
        unvisited: Vec::new(),
        skipped_samples: Vec::new(),
    };
    let mut queue = VecDeque::new();
    let mut seen = BTreeSet::new();
    result.enqueue(&mut queue, limits, &mut seen, &observed)?;
    let mut stopped = None;
    while let Some(item) = queue.pop_front() {
        let (source, action, sample) = match &item {
            Trial::Action { run, action } => (*run, Some(action), result.runs[*run].sample),
            Trial::Sample(sample) => (sample.observed_in, None, Some(*sample)),
        };
        let left = remaining()?;
        let parent = &result.runs[source];
        let cost = parent.trace.steps().len() + usize::from(action.is_some());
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
            result.gap(item, reason, false);
            continue;
        }
        result.attempts += 1;
        result.steps += cost;
        let reason = match execute(parent, action, sample, left)? {
            Attempt::TimeLimit => {
                stopped = Some("time-limit");
                "time-limit"
            }
            Attempt::Failed => "execution-failed",
            Attempt::Unverified => "unverified-repeat",
            Attempt::Observed(trace, _)
                if !action.map_or_else(
                    || same_sample_plan(&parent.trace, &trace),
                    |action| trace.extends(&parent.trace, action),
                ) =>
            {
                "prefix-mismatch"
            }
            Attempt::Observed(_, ref provenance)
                if action.is_none()
                    && sample.is_some_and(|s| !observed(provenance).contains(&s.index)) =>
            {
                "sample-unobserved"
            }
            Attempt::Observed(trace, provenance) => {
                let bytes = size(&trace)?;
                if result.trace_bytes + bytes <= MAX_TRACE_BYTES {
                    result.trace_bytes += bytes;
                    result.runs.push(Run {
                        parent: action.map(|_| source),
                        sample,
                        trace,
                        provenance,
                    });
                    result.enqueue(&mut queue, limits, &mut seen, &observed)?;
                    continue;
                }
                stopped = Some("memory-limit");
                "memory-limit"
            }
        };
        result.gap(item, reason, true);
    }
    Ok(result)
}

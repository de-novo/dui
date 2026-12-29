//! Retain only verified paths whose prefixes are still valid. A search visits
//! each retained path at most once, in the normal breadth-first order.
use super::{Action, Run, Trace};

pub struct Retained<T> {
    runs: Vec<Option<Run<T>>>,
}

impl<T> Retained<T> {
    pub fn from_runs(previous: Vec<Run<T>>, valid: impl IntoIterator<Item = bool>) -> Self {
        let mut runs: Vec<Option<Run<T>>> = Vec::with_capacity(previous.len());
        let mut valid = valid.into_iter();
        for run in previous {
            let current = valid.next().unwrap_or(false);
            let valid_parent = match run.parent {
                None => runs.is_empty(),
                Some(index) => runs.get(index).is_some_and(Option::is_some),
            };
            runs.push((valid_parent && current).then_some(run));
        }
        Self { runs }
    }

    pub fn len(&self) -> usize {
        self.runs.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(Option::is_none)
    }

    pub fn seed(&mut self) -> Option<Run<T>> {
        self.runs.first_mut()?.take()
    }

    pub fn child(&mut self, parent: &Trace, action: &Action) -> Option<Run<T>> {
        self.runs
            .iter_mut()
            .skip(1)
            .find(|slot| {
                slot.as_ref()
                    .is_some_and(|run| run.trace.extends(parent, action))
            })?
            .take()
    }
}

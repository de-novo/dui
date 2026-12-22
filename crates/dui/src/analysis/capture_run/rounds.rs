//! Keeps how many states each scenario planned, captured and left out.

use super::{scenario_queue::Scenario, state_fill::StateFill};
use dui_core::discovery::FillTermination;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Rounds {
    filled: Vec<Value>,
    /// Scenario → its name in the manifest and the plan indices a recheck captured.
    rechecked: BTreeMap<String, (Value, BTreeSet<usize>)>,
    pub remaining: usize,
}

impl Rounds {
    pub fn record(
        &mut self,
        scenario: &Scenario,
        fill: &StateFill<'_>,
        termination: FillTermination,
    ) {
        let name = &scenario.spec["name"];
        if let Some(target) = &scenario.target {
            let (_, indices) = self
                .rechecked
                .entry(scenario.name.clone())
                .or_insert_with(|| (name.clone(), BTreeSet::new()));
            indices.insert(target.plan_index);
        } else {
            self.filled.push(json!({
                "scenario": scenario.name,
                "name": name,
                "plannedStates": fill.done(),
                "remainingStates": fill.pending().len(),
                "termination": termination,
            }));
        }
        self.remaining += fill.pending().len();
    }

    pub fn into_report(self) -> Vec<Value> {
        let mut rounds = self.filled;
        rounds.extend(
            self.rechecked
                .into_iter()
                .map(|(scenario, (name, indices))| {
                    json!({
                        "scenario": scenario,
                        "name": name,
                        "plannedStates": indices.len(),
                        "remainingStates": 0,
                        "termination": FillTermination::Exhausted,
                    })
                }),
        );
        rounds
    }
}

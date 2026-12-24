//! Decides which states of one scenario are captured next and when to stop.

use super::{evidence::ScenarioEvidence, run_inputs::SlotValues, scenario_queue::Scenario};
use crate::failure;
use dui_core::discovery::{FillTermination, assertions, candidates_with_observed};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct StateFill<'a> {
    facts: &'a [Value],
    spec: &'a Value,
    /// The best next state comes first.
    pending: Vec<SlotValues>,
    done: BTreeSet<String>,
    stagnant_rounds: usize,
    stagnation_limit: Option<usize>,
}

impl<'a> StateFill<'a> {
    /// Starts with the unmodified screen, or with the only state a recheck asks for.
    pub fn new(scenario: &'a Scenario, facts: &'a [Value]) -> Result<Self, (u8, Value)> {
        let first = scenario
            .target
            .as_ref()
            .map(|target| BTreeMap::deserialize(&target.input))
            .transpose()
            .map_err(crate::replay::io)?
            .unwrap_or_default();
        Ok(Self {
            facts,
            spec: &scenario.spec,
            pending: vec![first],
            done: BTreeSet::new(),
            stagnant_rounds: 0,
            stagnation_limit: scenario.spec["maxNoImprovementRounds"]
                .as_u64()
                .map(|n| n as usize),
        })
    }

    pub fn next(&self) -> Option<SlotValues> {
        self.pending.first().cloned()
    }

    pub fn begin(&mut self, row: &SlotValues) -> Result<(), (u8, Value)> {
        let row = serde_json::to_string(row).map_err(|e| failure(3, &e.to_string()))?;
        self.done.insert(row);
        Ok(())
    }

    /// Ends the fill of a recheck, which asks for one state only.
    pub fn finish(&mut self) {
        self.pending.clear();
    }

    pub fn done(&self) -> usize {
        self.done.len()
    }

    pub fn pending(&self) -> &[SlotValues] {
        &self.pending
    }

    /// Plans the states the evidence so far makes reachable, plus one open state for each of
    /// `unopened_overlays`. States that can reach a branch outcome nobody has seen come first.
    pub fn plan<'o>(
        &mut self,
        evidence: &ScenarioEvidence,
        unopened_overlays: impl Iterator<Item = &'o String>,
        hits: &BTreeSet<String>,
    ) {
        let known =
            candidates_with_observed(self.facts, &evidence.active_slots, &evidence.select_options);
        let open_states = unopened_overlays.map(|id| BTreeMap::from([(id.clone(), json!(true))]));
        self.pending = known
            .into_iter()
            .chain(open_states)
            .filter(|row| !self.done.contains(&json!(row).to_string()))
            .collect();
        let (facts, spec) = (self.facts, self.spec);
        self.pending.sort_by_cached_key(|candidate| {
            let checks = assertions(facts, candidate, spec);
            let checks = checks.as_array().map(Vec::as_slice).unwrap_or_default();
            let bound = candidate
                .keys()
                .all(|slot| checks.iter().any(|check| check["slot"] == *slot));
            let reaches_new_branch = checks
                .iter()
                .any(|check| check["hit"].as_str().is_some_and(|hit| !hits.contains(hit)));
            (
                !reaches_new_branch,
                !bound,
                candidate.len(),
                json!(candidate).to_string(),
            )
        });
    }

    /// Notes whether the last state showed anything new, and stops after the manifest's limit
    /// of rounds without improvement.
    pub fn stop_after(&mut self, improved: bool) -> Option<FillTermination> {
        if improved {
            self.stagnant_rounds = 0;
            return None;
        }
        self.stagnant_rounds += 1;
        (self
            .stagnation_limit
            .is_some_and(|limit| self.stagnant_rounds >= limit)
            && !self.pending.is_empty())
        .then_some(FillTermination::NoImprovement)
    }
}

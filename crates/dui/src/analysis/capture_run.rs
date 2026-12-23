//! Plans, captures and judges every state of a run and writes its report.
//!
//! `scenario_queue` says which screen comes next and `state_fill` which of its states. `capturer`
//! asks the cache or the renderer for a `planned_state`, and `evidence` judges the answer, with
//! `visual_witness` for changes only the image shows. `rounds`, `screen_discovery` and `report`
//! write down what the run did. Everything reads `run_inputs`, which does not change.

mod capturer;
mod evidence;
mod planned_state;
mod report;
mod rounds;
mod run_inputs;
mod scenario_queue;
mod screen_discovery;
mod state_fill;
mod visual_witness;

pub(super) use run_inputs::CaptureRequest;

use super::overlays::{clicked_overlay_cells, present_fact_overlay};
use crate::{Reply, cache::CellCache, ports::Renderer};
use capturer::Capturer;
use dui_core::discovery::{FillTermination, assertions};
use evidence::{EvidenceCollector, RunEvidence, ScenarioEvidence, StateCapture};
use planned_state::{CaptureSubject, CellLabels, StateRequest};
use report::FinishedRun;
use rounds::Rounds;
use run_inputs::RunInputs;
use scenario_queue::{Scenario, ScenarioQueue};
use serde_json::Value;
use state_fill::StateFill;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

/// Captures every scenario of the request, following links as they appear, and writes the run.
pub(super) fn execute(
    renderer: Option<&mut dyn Renderer>,
    request: &CaptureRequest<'_>,
    browser_version: Option<Value>,
    cache: Option<&mut CellCache>,
) -> Reply {
    let started = Instant::now();
    let inputs = RunInputs::new(request)?;
    let mut queue = ScenarioQueue::new(&inputs)?;
    let cache = cache.filter(|_| !queue.is_recheck());
    // The run borrows the renderer for less time than the caller does.
    let renderer = renderer.map(|renderer| renderer as &mut dyn Renderer);
    let mut run = CaptureRun {
        capturer: Capturer::new(renderer, cache, inputs.out),
        inputs,
        evidence: RunEvidence::default(),
        cells: Vec::new(),
        rounds: Rounds::default(),
        seen_slots: BTreeSet::new(),
        rendered_overlays: BTreeSet::new(),
        opened_overlays: BTreeMap::new(),
    };
    while let Some(scenario) = queue.next(&run.inputs) {
        run.capture_scenario(&scenario, &mut queue)?;
    }
    let promoted = clicked_overlay_cells(&run.cells, &run.inputs.languages);
    run.evidence.verified += promoted.len();
    run.cells.extend(promoted);
    FinishedRun {
        inputs: run.inputs,
        evidence: run.evidence,
        cells: run.cells,
        rounds: run.rounds,
        links: queue.into_links(),
        seen_slots: run.seen_slots,
        rendered_overlays: run.rendered_overlays.len(),
        browser_version,
        started,
    }
    .write(&mut run.capturer)
}

struct CaptureRun<'a, 'r> {
    inputs: RunInputs<'a>,
    capturer: Capturer<'r>,
    evidence: RunEvidence,
    cells: Vec<Value>,
    rounds: Rounds,
    seen_slots: BTreeSet<String>,
    rendered_overlays: BTreeSet<String>,
    /// Compiler-found dialogs that were opened, by the language the route is bound to: a dialog
    /// captured on a bound route cannot stand in for another language.
    opened_overlays: BTreeMap<Option<&'a str>, BTreeSet<String>>,
}

impl CaptureRun<'_, '_> {
    fn capture_scenario(
        &mut self,
        scenario: &Scenario,
        queue: &mut ScenarioQueue,
    ) -> Result<(), (u8, Value)> {
        if scenario.target.is_none() {
            self.capturer
                .prefetch(&self.inputs, scenario, queue.waiting())?;
        }
        self.evidence.visual.enter_scenario(&scenario.name);
        let mut seen = ScenarioEvidence::default();
        let mut fill = StateFill::new(scenario, self.inputs.facts)?;
        let termination = self.capture_states(scenario, &mut fill, &mut seen)?;
        queue.follow_links(scenario, &self.cells);
        self.plan_unattempted(scenario, &fill);
        self.rounds.record(scenario, &fill, termination);
        self.seen_slots.extend(seen.active_slots);
        Ok(())
    }

    fn capture_states(
        &mut self,
        scenario: &Scenario,
        fill: &mut StateFill<'_>,
        seen: &mut ScenarioEvidence,
    ) -> Result<FillTermination, (u8, Value)> {
        let mut scenario_overlays = BTreeSet::new();
        while let Some(row) = fill.next() {
            let plan_index = scenario
                .target
                .as_ref()
                .map_or(fill.done(), |target| target.plan_index);
            let known = (self.evidence.hits.len(), seen.active_slots.len());
            fill.begin(&row)?;
            let checks = assertions(self.inputs.facts, &row, &scenario.spec);
            let state = StateRequest {
                row: &row,
                checks: &checks,
                plan_index,
                opens_overlay: !row.is_empty()
                    && row
                        .keys()
                        .all(|slot| self.inputs.overlay_facts.contains_key(slot)),
            };
            for locale in self.locales(scenario) {
                self.capture_state(scenario, state, locale, seen)?;
            }
            if scenario.target.is_some() {
                fill.finish();
                break;
            }
            self.note_overlays(scenario, state, &mut scenario_overlays);
            let opened = self
                .opened_overlays
                .entry(self.inputs.languages.bound(scenario.path()))
                .or_default();
            fill.plan(
                seen,
                scenario_overlays.difference(opened),
                &self.evidence.hits,
            );
            let improved = self.evidence.hits.len() > known.0 || seen.active_slots.len() > known.1;
            if plan_index > 0
                && let Some(termination) = fill.stop_after(improved)
            {
                return Ok(termination);
            }
        }
        Ok(FillTermination::Exhausted)
    }

    fn locales<'s>(&self, scenario: &'s Scenario) -> Vec<Option<&'s str>>
    where
        Self: 's,
    {
        match &scenario.target {
            Some(target) => vec![target.locale.as_deref()],
            None => self.inputs.languages.of(scenario.path()),
        }
    }

    /// Captures one state in one language at every width.
    fn capture_state(
        &mut self,
        scenario: &Scenario,
        state: StateRequest<'_>,
        locale: Option<&str>,
        seen: &mut ScenarioEvidence,
    ) -> Result<(), (u8, Value)> {
        let target_width = scenario
            .target
            .as_ref()
            .map(|target| BTreeSet::from([target.width]));
        let widths = target_width.as_ref().unwrap_or(self.inputs.widths);
        let capture = StateCapture {
            scenario,
            state,
            locale,
            subject: CaptureSubject::new(scenario, state, locale),
            labels: CellLabels::new(scenario, state.row, state.plan_index, locale),
        };
        let mut ready = BTreeMap::new();
        if state.plan_index == 0 && scenario.target.is_none() {
            ready = self.capturer.take_prefetched(scenario, locale, widths);
        }
        if !self.inputs.plan_only {
            self.capturer
                .capture_widths(&capture.subject, widths, &mut ready)?;
        }
        let mut collector = EvidenceCollector {
            inputs: &self.inputs,
            capturer: &mut self.capturer,
            run: &mut self.evidence,
            scenario: seen,
        };
        for &width in widths {
            self.cells
                .push(collector.cell(&capture, width, &mut ready)?);
        }
        Ok(())
    }

    /// Notes which compiler-found dialogs the baseline rendered, and presents the ones this state
    /// opened as screens of their own.
    fn note_overlays(
        &mut self,
        scenario: &Scenario,
        state: StateRequest<'_>,
        scenario_overlays: &mut BTreeSet<String>,
    ) {
        // This state's cells are the most recent ones.
        let of_this_state =
            |c: &&mut Value| c["scenario"] == scenario.name && c["planIndex"] == state.plan_index;
        let facts = &self.inputs.overlay_facts;
        if state.opens_overlay {
            self.opened_overlays
                .entry(self.inputs.languages.bound(scenario.path()))
                .or_default()
                .extend(state.row.keys().cloned());
        }
        for cell in self.cells.iter_mut().rev().take_while(of_this_state) {
            if state.plan_index == 0 {
                scenario_overlays.extend(
                    cell["observation"]["overlaySlots"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .filter(|id| facts.contains_key(*id))
                        .map(str::to_owned),
                );
            }
            if state.opens_overlay {
                present_fact_overlay(cell, state.row, facts);
            }
        }
        if state.plan_index == 0 {
            self.rendered_overlays
                .extend(scenario_overlays.iter().cloned());
        }
    }

    /// Keeps every planned state that was not attempted in the report.
    fn plan_unattempted(&mut self, scenario: &Scenario, fill: &StateFill<'_>) {
        for (offset, row) in fill.pending().iter().enumerate() {
            for locale in self.locales(scenario) {
                let labels = CellLabels::new(scenario, row, fill.done() + offset, locale);
                let cells = self
                    .inputs
                    .widths
                    .iter()
                    .map(|&width| labels.not_rendered(width));
                self.cells.extend(cells);
            }
        }
    }
}

/// Runs without languages or a cache, for tests of the planner.
#[cfg(test)]
pub(crate) fn execute_with(
    renderer: Option<&mut dyn Renderer>,
    analysis: &Value,
    spec: &Value,
    out: &std::path::Path,
    widths: &BTreeSet<u32>,
    browser_version: Option<Value>,
) -> Reply {
    let request = CaptureRequest {
        analysis,
        spec,
        out,
        widths,
        locales: &Default::default(),
    };
    execute(renderer, &request, browser_version, None)
}

#[cfg(test)]
mod tests;

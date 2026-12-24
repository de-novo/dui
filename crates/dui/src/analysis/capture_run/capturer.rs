//! Takes captures with the renderer, alone or several at a time, unless the cell cache holds them.

use super::{
    planned_state::{CaptureSubject, StateRequest},
    run_inputs::{RunInputs, SlotValues},
    scenario_queue::Scenario,
};
use crate::{
    cache::{CacheLookup, CellCache},
    failure,
    host::resolve_capture_concurrency,
    ports::{CaptureBatchJob, Renderer},
};
use dui_core::{
    discovery::assertions,
    model::{CacheInputs, CellStatus},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::Path,
};
use tempfile::NamedTempFile;

/// What the renderer answered, with the image it wrote still in a temporary file.
pub(super) struct StagedCapture {
    pub image: NamedTempFile,
    pub result: Result<Value, String>,
}

/// A capture that waits to be taken together with others.
struct CaptureJob {
    spec: Value,
    width: u32,
    image: NamedTempFile,
}

type PrefetchKey = (String, String, Option<String>, u32);

pub(super) struct Capturer<'r> {
    renderer: Option<&'r mut dyn Renderer>,
    cache: Option<&'r mut CellCache>,
    out: &'r Path,
    /// First-state captures of upcoming scenarios, taken together in parallel browsers and
    /// consumed in the usual order.
    prefetched: BTreeMap<PrefetchKey, StagedCapture>,
    prefetched_scenarios: BTreeSet<(String, String)>,
}

impl<'r> Capturer<'r> {
    pub fn new(
        renderer: Option<&'r mut dyn Renderer>,
        cache: Option<&'r mut CellCache>,
        out: &'r Path,
    ) -> Self {
        Self {
            renderer,
            cache,
            out,
            prefetched: BTreeMap::new(),
            prefetched_scenarios: BTreeSet::new(),
        }
    }

    pub fn has_renderer(&self) -> bool {
        self.renderer.is_some()
    }

    /// The renderer can read a screen's links without a browser or emulator.
    pub fn plans_without_heavy_runtime(&self) -> bool {
        self.renderer
            .as_deref()
            .is_some_and(|renderer| renderer.plans_without_heavy_runtime())
    }

    pub fn cache(&self) -> Option<&CellCache> {
        self.cache.as_deref()
    }

    pub fn cache_inputs(&self, subject: &CaptureSubject<'_>, width: u32) -> Option<CacheInputs> {
        self.cache.as_deref()?.build_inputs(
            subject.scenario,
            &subject.spec,
            subject.row,
            width,
            subject.locale,
        )
    }

    pub fn look_up(&mut self, inputs: Option<&CacheInputs>) -> Option<CacheLookup> {
        Some(self.cache.as_deref_mut()?.lookup(inputs?, self.out))
    }

    fn is_cached(&mut self, subject: &CaptureSubject<'_>, width: u32) -> bool {
        let inputs = self.cache_inputs(subject, width);
        matches!(self.look_up(inputs.as_ref()), Some(CacheLookup::Hit { .. }))
    }

    /// Takes one capture now.
    pub fn capture(
        &mut self,
        subject: &CaptureSubject<'_>,
        width: u32,
    ) -> Result<Option<StagedCapture>, (u8, Value)> {
        let image = self.staged_image()?;
        Ok(self.renderer.as_deref_mut().map(|renderer| StagedCapture {
            result: renderer
                .capture(&subject.spec, &json!(subject.row), width, image.path())
                .map_err(|e| e.to_string()),
            image,
        }))
    }

    /// Moves a judged image to its place in the run, through the cache when there is one.
    pub fn keep(
        &mut self,
        staged: NamedTempFile,
        inputs: Option<&CacheInputs>,
        evidence: &EvidenceImage<'_>,
    ) -> Result<(), (u8, Value)> {
        let target = self.out.join(evidence.name);
        if let Some(cache) = self.cache.as_deref_mut() {
            cache
                .store_rendered(
                    inputs,
                    evidence.bytes,
                    &target,
                    evidence.status,
                    evidence.observation,
                )
                .map_err(|e| failure(3, &e))
        } else {
            staged
                .persist(&target)
                .map(|_| ())
                .map_err(|e| failure(3, &e.to_string()))
        }
    }

    /// Takes the first state of this and the next scenarios in one batch, when captures run in
    /// parallel and this scenario was not part of an earlier batch.
    pub fn prefetch(
        &mut self,
        inputs: &RunInputs<'_>,
        current: &Scenario,
        waiting: &VecDeque<(String, Value)>,
    ) -> Result<(), (u8, Value)> {
        let concurrency = resolve_capture_concurrency(&current.spec);
        if concurrency <= 1
            || !self.has_renderer()
            || (inputs.plan_only && !self.plans_without_heavy_runtime())
            || self
                .prefetched_scenarios
                .contains(&(current.name.clone(), current.path().to_owned()))
        {
            return Ok(());
        }
        let wanted = concurrency * 2;
        let mut jobs = Vec::new();
        self.push_first_state(inputs, current, &mut jobs)?;
        for (name, spec) in waiting {
            if jobs.len() >= wanted {
                break;
            }
            let mut upcoming = Scenario {
                name: name.clone(),
                spec: spec.clone(),
                target: None,
            };
            inputs.prepare_case(&mut upcoming.spec);
            self.push_first_state(inputs, &upcoming, &mut jobs)?;
        }
        let captured = self.capture_together(&json!({}), jobs);
        self.prefetched.extend(captured);
        Ok(())
    }

    fn push_first_state(
        &mut self,
        inputs: &RunInputs<'_>,
        scenario: &Scenario,
        jobs: &mut Vec<(PrefetchKey, CaptureJob)>,
    ) -> Result<(), (u8, Value)> {
        if !inputs.plan_only && scenario.lacks_authentication() {
            return Ok(());
        }
        let path = scenario.path();
        if !self
            .prefetched_scenarios
            .insert((scenario.name.clone(), path.to_owned()))
        {
            return Ok(());
        }
        let row = SlotValues::new();
        let checks = assertions(inputs.facts, &row, &scenario.spec);
        let first_state = StateRequest {
            row: &row,
            checks: &checks,
            plan_index: 0,
            opens_overlay: false,
        };
        for locale in inputs.languages.of(path) {
            let subject = CaptureSubject::new(scenario, first_state, locale);
            for &width in inputs.widths {
                if inputs.plan_only && width != inputs.discovery_width() {
                    continue;
                }
                if self.is_cached(&subject, width) {
                    continue;
                }
                let key = (
                    scenario.name.clone(),
                    path.to_owned(),
                    locale.map(str::to_owned),
                    width,
                );
                jobs.push((key, self.job(&subject, width)?));
            }
        }
        Ok(())
    }

    /// The captures of the scenario's first state that an earlier batch already took.
    pub fn take_prefetched(
        &mut self,
        scenario: &Scenario,
        locale: Option<&str>,
        widths: &BTreeSet<u32>,
    ) -> BTreeMap<u32, StagedCapture> {
        widths
            .iter()
            .filter_map(|&width| {
                let key = (
                    scenario.name.clone(),
                    scenario.path().to_owned(),
                    locale.map(str::to_owned),
                    width,
                );
                Some((width, self.prefetched.remove(&key)?))
            })
            .collect()
    }

    /// Takes the state's remaining widths in one batch, when captures run in parallel.
    pub fn capture_widths(
        &mut self,
        subject: &CaptureSubject<'_>,
        widths: &BTreeSet<u32>,
        ready: &mut BTreeMap<u32, StagedCapture>,
    ) -> Result<(), (u8, Value)> {
        if widths.len() < 2
            || !self.has_renderer()
            || resolve_capture_concurrency(&subject.spec) <= 1
        {
            return Ok(());
        }
        let mut jobs = Vec::new();
        for &width in widths {
            if !ready.contains_key(&width) && !self.is_cached(subject, width) {
                jobs.push((width, self.job(subject, width)?));
            }
        }
        ready.extend(self.capture_together(&json!(subject.row), jobs));
        Ok(())
    }

    /// Takes the jobs in one batch. A single job gains nothing from that and is left for later.
    fn capture_together<K>(
        &mut self,
        input: &Value,
        jobs: Vec<(K, CaptureJob)>,
    ) -> Vec<(K, StagedCapture)> {
        let Some(renderer) = self.renderer.as_deref_mut().filter(|_| jobs.len() >= 2) else {
            return Vec::new();
        };
        let batch: Vec<CaptureBatchJob<'_>> = jobs
            .iter()
            .map(|(_, job)| CaptureBatchJob {
                spec: &job.spec,
                input,
                width: job.width,
                image: job.image.path(),
            })
            .collect();
        let results = renderer.capture_batch(&batch);
        jobs.into_iter()
            .zip(results)
            .map(|((key, job), result)| {
                let image = job.image;
                (key, StagedCapture { image, result })
            })
            .collect()
    }

    fn job(&self, subject: &CaptureSubject<'_>, width: u32) -> Result<CaptureJob, (u8, Value)> {
        Ok(CaptureJob {
            spec: subject.spec.clone(),
            width,
            image: self.staged_image()?,
        })
    }

    fn staged_image(&self) -> Result<NamedTempFile, (u8, Value)> {
        NamedTempFile::new_in(self.out).map_err(|e| failure(3, &e.to_string()))
    }

    /// Renders saved snapshots back in the browsers that took the captures.
    pub fn render_back(
        &mut self,
        concurrency: usize,
        jobs: &[dui_ports::RenderBackJob<'_>],
    ) -> Vec<Result<f64, String>> {
        match self.renderer.as_deref_mut() {
            Some(renderer) => renderer.render_back_batch(jobs),
            None => crate::chromium::render_back_in(&mut Vec::new(), None, concurrency, jobs),
        }
    }
}

/// A judged image that belongs to the run's evidence.
pub(super) struct EvidenceImage<'e> {
    pub name: &'e str,
    pub bytes: &'e [u8],
    pub status: &'e CellStatus,
    pub observation: &'e Value,
}

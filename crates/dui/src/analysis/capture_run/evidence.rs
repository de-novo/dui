//! Judges what a capture shows and turns it into the cell of its state and width.

use super::{
    capturer::{Capturer, EvidenceImage, StagedCapture},
    planned_state::{CaptureSubject, CellLabels, StateRequest},
    run_inputs::RunInputs,
    scenario_queue::Scenario,
    visual_witness::VisualWitness,
};
use crate::{
    analysis::{cell_intent::verification_intent, slot_options::collect_select_slot_options},
    cache::CacheLookup,
    failure,
};
use dui_core::{
    model::{CacheInputs, CacheKey, CacheOutcome, CellStatus},
    verification::analyze_url_match,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};
use tempfile::NamedTempFile;

/// What all captures of the run have shown so far.
#[derive(Default)]
pub(super) struct RunEvidence {
    pub hits: BTreeSet<String>,
    pub verified: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    /// Cache hits whose stored verdict differs from this build's verifier.
    pub recomputed_verdicts: usize,
    pub visual: VisualWitness,
}

/// What the captures of one scenario have shown so far.
#[derive(Default)]
pub(super) struct ScenarioEvidence {
    pub active_slots: BTreeSet<String>,
    /// Real choices of string slots, read from the select boxes of the baseline.
    pub select_options: BTreeMap<String, Vec<Value>>,
}

/// One state in one language, about to be captured at each width.
pub(super) struct StateCapture<'a> {
    pub scenario: &'a Scenario,
    pub state: StateRequest<'a>,
    pub locale: Option<&'a str>,
    pub subject: CaptureSubject<'a>,
    pub labels: CellLabels<'a>,
}

struct CachedCell {
    key: CacheKey,
    image_name: String,
    status: CellStatus,
    observation: Value,
}

/// How this run came to a rendered cell: what it asked the cache for and why that missed.
struct Origin {
    inputs: Option<CacheInputs>,
    miss: Option<CacheOutcome>,
}

/// Collects what the cells of one scenario prove.
pub(super) struct EvidenceCollector<'c, 'a, 'r> {
    pub inputs: &'c RunInputs<'a>,
    pub capturer: &'c mut Capturer<'r>,
    pub run: &'c mut RunEvidence,
    pub scenario: &'c mut ScenarioEvidence,
}

impl EvidenceCollector<'_, '_, '_> {
    /// Fills one cell: from the cache, from a capture taken ahead, or with a capture taken now.
    pub fn cell(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        ready: &mut BTreeMap<u32, StagedCapture>,
    ) -> Result<Value, (u8, Value)> {
        let labels = &capture.labels;
        let plan_only = self.inputs.plan_only;
        if !plan_only && capture.scenario.lacks_authentication() {
            return Ok(labels.unrenderable(width, "requires authentication"));
        }
        if !self.capturer.has_renderer() {
            return Ok(if plan_only {
                labels.not_rendered(width)
            } else {
                labels.unrenderable(width, "no-render-env")
            });
        }
        let inputs = self.capturer.cache_inputs(&capture.subject, width);
        let miss = match self.capturer.look_up(inputs.as_ref()) {
            Some(CacheLookup::Hit {
                key,
                image_name,
                status,
                observation,
            }) => {
                let cached = CachedCell {
                    key,
                    image_name,
                    status,
                    observation,
                };
                return Ok(self.cached_cell(capture, width, cached, inputs.as_ref()));
            }
            Some(CacheLookup::Miss { outcome }) => Some(outcome),
            None => None,
        };
        let reads_links = capture.state.plan_index == 0 && width == self.inputs.discovery_width();
        if plan_only && !(reads_links && self.capturer.plans_without_heavy_runtime()) {
            return Ok(labels.not_rendered(width));
        }
        self.run.cache_misses += usize::from(miss.is_some());
        let staged = match ready.remove(&width) {
            Some(staged) => Some(staged),
            None => self.capturer.capture(&capture.subject, width)?,
        };
        let Some(staged) = staged else {
            return Ok(labels.unrenderable(width, "no-render-env"));
        };
        self.rendered_cell(capture, width, staged, Origin { inputs, miss })
    }

    /// The stored verdict may come from an older verifier; judges the stored observation with
    /// this build's.
    fn cached_cell(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        cached: CachedCell,
        inputs: Option<&CacheInputs>,
    ) -> Value {
        let CachedCell {
            key,
            image_name,
            status: stored_status,
            observation,
        } = cached;
        self.run.cache_hits += 1;
        let image_hash = image_name.split('-').next().unwrap_or(&image_name);
        self.record_observation(capture, width, image_hash, &observation);
        self.run.visual.recall(capture.state.row, &observation);
        let witnessed: BTreeSet<String> = observation["visualWitness"]
            .as_object()
            .map(|w| w.keys().cloned().collect())
            .unwrap_or_default();
        let reason = self.unmet_intent(capture, width, &observation, &witnessed);
        self.run.verified += usize::from(reason.is_none());
        self.run.recomputed_verdicts += usize::from(stored_status.reason() != reason.as_deref());

        let mut cell = capture.labels.cell(width);
        cell["image"] = json!(image_name);
        add_verdict(&mut cell, capture, reason.as_deref(), observation);
        cell["cache"] = json!(CacheOutcome::Hit { key });
        add_query_differences(&mut cell);
        add_source_files(&mut cell, inputs);
        self.add_locale_audit(&mut cell, capture.locale);
        capture.labels.add_locale(&mut cell);
        cell
    }

    fn rendered_cell(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        staged: StagedCapture,
        origin: Origin,
    ) -> Result<Value, (u8, Value)> {
        let StagedCapture { image, result } = staged;
        let mut cell = match result {
            Ok(observation) => {
                self.observed_cell(capture, width, image, observation, origin.inputs.as_ref())?
            }
            Err(reason) => {
                let mut cell = capture.labels.cell(width);
                cell["status"] = json!("unverified");
                cell["reason"] = json!(reason);
                cell
            }
        };
        if let Some(outcome) = origin.miss {
            cell["cache"] = json!(outcome);
        }
        add_source_files(&mut cell, origin.inputs.as_ref());
        capture.labels.add_locale(&mut cell);
        Ok(cell)
    }

    fn observed_cell(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        image: NamedTempFile,
        mut observation: Value,
        inputs: Option<&CacheInputs>,
    ) -> Result<Value, (u8, Value)> {
        // Timing describes this run, not the screen: keep it on the cell, out of the cached
        // observation.
        let timing = observation
            .as_object_mut()
            .and_then(|fields| fields.remove("timing"));
        let bytes = fs::read(image.path()).map_err(|e| failure(3, &e.to_string()))?;
        let image_hash = format!("{:x}", Sha256::digest(&bytes));
        let image_name = format!("{image_hash}-{width}.png");
        self.record_observation(capture, width, &image_hash, &observation);
        let witnessed = self.witness_slots(capture, width, &image_hash, &mut observation);
        let reason = self.unmet_intent(capture, width, &observation, &witnessed);

        if !self.inputs.plan_only {
            self.run.verified += usize::from(reason.is_none());
            let status = match &reason {
                None => CellStatus::verified(),
                Some(reason) => CellStatus::unverified(reason.clone())
                    .unwrap_or_else(|_| CellStatus::verified()),
            };
            let evidence = EvidenceImage {
                name: &image_name,
                bytes: &bytes,
                status: &status,
                observation: &observation,
            };
            self.capturer.keep(image, inputs, &evidence)?;
        }
        let mut cell = capture.labels.cell(width);
        cell["image"] = json!(image_name);
        add_verdict(&mut cell, capture, reason.as_deref(), observation);
        if let Some(timing) = timing {
            cell["timing"] = timing;
        }
        if self.inputs.plan_only {
            withdraw_evidence(&mut cell);
        }
        add_query_differences(&mut cell);
        self.add_locale_audit(&mut cell, capture.locale);
        Ok(cell)
    }

    /// Records the slots and branch hits a capture reported; the first state is the baseline
    /// that later states are compared with.
    fn record_observation(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        image_hash: &str,
        observation: &Value,
    ) {
        if let Some(slots) = observation["slots"].as_object() {
            self.scenario.active_slots.extend(slots.keys().cloned());
            if capture.state.plan_index == 0 {
                self.run
                    .visual
                    .record_baseline(capture.locale, width, image_hash, slots);
                collect_select_slot_options(
                    observation,
                    self.inputs.facts,
                    &mut self.scenario.select_options,
                );
            }
        }
        self.run.hits.extend(
            observation["hits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
    }

    fn witness_slots(
        &mut self,
        capture: &StateCapture<'_>,
        width: u32,
        image_hash: &str,
        observation: &mut Value,
    ) -> BTreeSet<String> {
        if capture.state.plan_index == 0 {
            return BTreeSet::new();
        }
        let StateRequest { row, checks, .. } = capture.state;
        let witnesses = self
            .run
            .visual
            .witness(row, checks, capture.locale, width, image_hash);
        if !witnesses.is_empty()
            && let Some(fields) = observation.as_object_mut()
        {
            fields.insert("visualWitness".into(), json!(witnesses));
        }
        witnesses.into_keys().collect()
    }

    /// Why the observation does not show what the cell was meant to, if it does not.
    fn unmet_intent(
        &self,
        capture: &StateCapture<'_>,
        width: u32,
        observation: &Value,
        witnessed: &BTreeSet<String>,
    ) -> Option<String> {
        let spec = &capture.scenario.spec;
        let StateRequest { row, checks, .. } = capture.state;
        let intent = verification_intent(
            spec,
            width,
            row,
            checks,
            self.inputs.analysis,
            self.inputs.facts,
        );
        intent
            .failure_with(observation, witnessed)
            .map(|failure| intent.describe(&failure, observation, spec["readySelector"].as_str()))
    }

    fn add_locale_audit(&self, cell: &mut Value, locale: Option<&str>) {
        if let Some(locale) = locale {
            cell["localeAudit"] = self.inputs.languages.audit(locale, &cell["observation"]);
        }
    }
}

fn add_verdict(
    cell: &mut Value,
    capture: &StateCapture<'_>,
    reason: Option<&str>,
    observation: Value,
) {
    cell["status"] = json!(if reason.is_none() {
        "verified"
    } else {
        "unverified"
    });
    cell["checks"] = capture.state.checks.clone();
    cell["reason"] = json!(reason);
    cell["observation"] = observation;
}

/// A visit to read links is not evidence: its image was not kept and nothing was judged.
fn withdraw_evidence(cell: &mut Value) {
    if let Some(fields) = cell.as_object_mut() {
        fields.remove("image");
        fields.remove("checks");
        fields.insert("status".into(), json!("unverified"));
        fields.insert("reason".into(), json!("not-rendered"));
    }
}

/// Says how the query of the page the browser ended on differs from the requested one.
fn add_query_differences(cell: &mut Value) {
    let (Some(expected), Some(observed)) =
        (cell["path"].as_str(), cell["observation"]["path"].as_str())
    else {
        return;
    };
    let url_match = analyze_url_match(expected, observed);
    if !url_match.observed_query.is_empty() {
        cell["observedQuery"] = json!(url_match.observed_query);
    }
    if !url_match.normalized_query.is_empty() {
        cell["normalizedQuery"] = json!(url_match.normalized_query);
    }
}

fn add_source_files(cell: &mut Value, inputs: Option<&CacheInputs>) {
    if let Some(inputs) = inputs {
        cell["sourceFiles"] = json!(inputs.source_files.keys().collect::<Vec<_>>());
    }
}

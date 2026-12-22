//! Turns a finished run into its report, graph and facts files.

use super::{
    capturer::Capturer, evidence::RunEvidence, rounds::Rounds, run_inputs::RunInputs,
    scenario_queue::LinkedRoutes, screen_discovery::screen_discovery,
};
use crate::{
    Reply,
    analysis::{
        json_store::store, mock_diagnostics::collect_mock_diagnostics, thumbnails::thumbnails,
        timing::timing_summary,
    },
    cache::CellCache,
    host::resolve_capture_concurrency,
};
use dui_core::discovery::{graph, key};
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Instant};

pub(super) struct FinishedRun<'a> {
    pub inputs: RunInputs<'a>,
    pub evidence: RunEvidence,
    pub cells: Vec<Value>,
    pub rounds: Rounds,
    pub links: LinkedRoutes,
    pub seen_slots: BTreeSet<String>,
    /// Compiler-found dialogs that some screen rendered.
    pub rendered_overlays: usize,
    pub browser_version: Option<Value>,
    pub started: Instant,
}

impl FinishedRun<'_> {
    /// Writes the run's files. The run fails when a cell that could be rendered is not verified.
    pub fn write(self, capturer: &mut Capturer<'_>) -> Reply {
        let RunInputs {
            analysis,
            facts,
            spec,
            out,
            ..
        } = self.inputs;
        let complete = self.is_complete();
        let graph = graph(facts, &self.evidence.hits);
        let mut report = self.into_report(capturer.cache());
        add_render_back(&mut report, capturer, spec, out);
        if let Some(startup) = crate::chromium::browser_startup_report() {
            report["browserStartup"] = startup;
        }
        // Map cards draw a small copy of each capture while they are small on screen (#350). It is
        // derived from the PNG, so cached captures get theirs here too.
        if let Some(cells) = report["cells"].as_array() {
            let images: BTreeSet<&str> = cells.iter().filter_map(|c| c["image"].as_str()).collect();
            if !images.is_empty() {
                report["thumbnails"] = thumbnails(out, &images);
            }
        }
        let graph = crate::graph_view::with_cells(graph, &report)?;
        store(&out.join("report.json"), &report)?;
        store(&out.join("graph.json"), &graph)?;
        store(&out.join("facts.json"), analysis)?;
        if complete {
            Ok(report)
        } else {
            Err((5, report))
        }
    }

    /// A map without capture claims nothing about cells it did not render: it fails only when a
    /// cell it did capture (from the cache) is not verified.
    fn is_complete(&self) -> bool {
        let claimed = self
            .cells
            .iter()
            .filter(|c| !self.inputs.plan_only || c["reason"] != "not-rendered")
            .count();
        self.evidence.verified == claimed
            && self.cells.iter().all(|c| c["status"] != "unrenderable")
    }

    fn into_report(self, cache: Option<&CellCache>) -> Value {
        let Self {
            inputs,
            evidence,
            cells,
            ..
        } = self;
        let (analysis, spec) = (inputs.analysis, inputs.spec);
        let outcomes = branch_outcomes(inputs.facts);
        let mut coverage = crate::coverage::base(&cells);
        coverage["branchOutcomes"] = json!(outcomes.len());
        coverage["observedBranchOutcomes"] = json!(outcomes.intersection(&evidence.hits).count());
        let remaining = self.rounds.remaining;
        let mut report = json!({
            "browser": self.browser_version,
            "os": std::env::consts::OS,
            "scenarios": self.rounds.into_report(),
            "discoveredRoutes": self.links.paths,
            "unobservedSlots": unobserved_slots(inputs.facts, &self.seen_slots),
            "diagnostics": analysis["diagnostics"],
            "sourceFiles": analysis["sourceFiles"],
            "versions": analysis["versions"],
            "compiler": analysis["compiler"],
            "path": spec["path"],
            "remainingPlans": remaining,
            "coverage": coverage,
            "unobservedBranches": outcomes.difference(&evidence.hits).collect::<Vec<_>>(),
            "runtimeOnlyInstrumentedBranches": evidence.hits.difference(&outcomes).collect::<Vec<_>>(),
            "cells": cells,
        });
        let limitations = primitive_limitations(inputs.facts);
        if !limitations.is_empty() {
            report["primitiveLimitations"] = json!(limitations);
        }
        let mock_diagnostics = collect_mock_diagnostics(spec, analysis, &cells);
        if !mock_diagnostics.is_empty() {
            report["mockDiagnostics"] = json!(mock_diagnostics);
        }
        report["timings"] = timing_summary(&report["cells"], self.started.elapsed());
        report["overlayDiscovery"] = json!({
            "method": if inputs.compiler_overlays { "compiler" } else { "runtime" },
            "declared": inputs.overlay_facts.len(),
            "rendered": self.rendered_overlays,
            "captured": cells
                .iter()
                .filter(|c| c["overlay"]["method"] == "compiler")
                .count(),
        });
        if let Some(locales) = inputs.languages.summary(&cells) {
            report["locales"] = locales;
        }
        if let Some(cache) = cache {
            add_cache_use(&mut report, &evidence, cache);
        }
        if let Some(discovery) = screen_discovery(&inputs, &self.links, &cells, &mock_diagnostics) {
            report["screenDiscovery"] = discovery;
        }
        report
    }
}

/// Both outcomes of every branch the compiler found.
fn branch_outcomes(facts: &[Value]) -> BTreeSet<String> {
    facts
        .iter()
        .filter(|f| f["kind"] == "branch")
        .flat_map(|f| [format!("{}:true", key(f)), format!("{}:false", key(f))])
        .collect()
}

fn unobserved_slots(facts: &[Value], seen: &BTreeSet<String>) -> BTreeSet<String> {
    facts
        .iter()
        .filter(|f| f["kind"] == "slot")
        .map(key)
        .filter(|slot| !seen.contains(slot))
        .collect()
}

fn primitive_limitations(facts: &[Value]) -> Vec<Value> {
    facts
        .iter()
        .filter(|fact| fact["kind"] == "primitive")
        .filter(|fact| {
            fact["limitations"]
                .as_array()
                .is_some_and(|l| !l.is_empty())
        })
        .map(|fact| {
            json!({
                "primitive": fact["primitive"],
                "file": fact["file"],
                "line": fact["line"],
                "limitations": fact["limitations"],
            })
        })
        .collect()
}

fn add_cache_use(report: &mut Value, evidence: &RunEvidence, cache: &CellCache) {
    report["cache"] = json!({
        "hits": evidence.cache_hits,
        "misses": evidence.cache_misses,
        "build": cache.build(),
        "recomputedVerdicts": evidence.recomputed_verdicts,
        "rendered": evidence.cache_misses,
        "forced": cache.is_forced(),
    });
    let hashes = cache.source_file_hashes();
    if !hashes.is_empty() {
        report["sourceFileHashes"] = json!(hashes);
    }
}

/// Each HTML snapshot is rendered back after capture, in the capture's own browsers: at its
/// own width for its fidelity and, when the manifest asks (#323), at the screen's other
/// captured widths, which renders every pair again (46 s for a 301-page site).
fn add_render_back(
    report: &mut Value,
    capturer: &mut Capturer<'_>,
    spec: &Value,
    out: &std::path::Path,
) {
    let Some(cells) = report["cells"].as_array_mut() else {
        return;
    };
    let concurrency = resolve_capture_concurrency(spec);
    let (fidelity, reflow) =
        crate::chromium::snapshot_render_back(cells, out, spec["htmlReflow"] == true, |jobs| {
            capturer.render_back(concurrency, jobs)
        });
    let error = fidelity.get("error").cloned();
    if fidelity["measured"] != 0 || fidelity["reused"] != 0 || error.is_some() {
        report["htmlFidelity"] = fidelity;
    }
    if let Some(mut reflow) = reflow
        && (reflow["pairs"].as_array().is_some_and(|p| !p.is_empty()) || error.is_some())
    {
        if let Some(error) = error {
            reflow["error"] = error;
        }
        report["htmlReflow"] = reflow;
    }
}

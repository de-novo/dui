//! Owns what stays the same for every capture of a run.

use crate::{
    analysis::{
        locales::{Languages, LocaleEvidence},
        scenario_case::apply_generated,
        screen_assertions::prune_route_mismatched_screen_assertion,
    },
    failure,
};
use dui_core::discovery::key;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// The value each named slot is set to for one state.
pub(super) type SlotValues = BTreeMap<String, Value>;

/// What a run is asked to capture and where its files go.
pub(in crate::analysis) struct CaptureRequest<'a> {
    pub analysis: &'a Value,
    pub spec: &'a Value,
    pub out: &'a Path,
    pub widths: &'a BTreeSet<u32>,
    pub locales: &'a LocaleEvidence,
}

pub(super) struct RunInputs<'a> {
    pub analysis: &'a Value,
    pub facts: &'a [Value],
    pub spec: &'a Value,
    pub out: &'a Path,
    pub widths: &'a BTreeSet<u32>,
    pub languages: Languages<'a>,
    /// Dialogs from the compiler's facts are opened by setting their open prop, not by
    /// clicking guessed triggers. Runtime trigger probing stays for projects without a compiler.
    pub overlay_facts: BTreeMap<String, &'a Value>,
    pub compiler_overlays: bool,
    /// A map without evidence (docs/en/web-viewer.md#shared-screen-maps): cached captures are
    /// reused, each screen's first state is loaded once at the widest width to read its links,
    /// and every other cell is planned as `not-rendered`.
    pub plan_only: bool,
}

impl<'a> RunInputs<'a> {
    pub fn new(request: &CaptureRequest<'a>) -> Result<Self, (u8, Value)> {
        let CaptureRequest {
            analysis,
            spec,
            out,
            widths,
            locales,
        } = *request;
        let languages = Languages::new(spec, locales)?;
        let facts = analysis["facts"]
            .as_array()
            .ok_or_else(|| failure(3, "invalid facts"))?;
        let overlay_facts = facts
            .iter()
            .filter(|f| f["kind"] == "overlay")
            .map(|f| (key(f), f))
            .collect();
        // Only the Vite host instruments the app's source, so only there can the probe open them.
        let compiler_overlays = analysis["compiler"].as_str().is_some_and(|c| c != "none")
            && dui_core::surface::resolve_surface_id(spec) == dui_core::surface::SURFACE_VITE_WEB;
        Ok(Self {
            analysis,
            facts,
            spec,
            out,
            widths,
            languages,
            overlay_facts,
            compiler_overlays,
            plan_only: spec["capture"] == false,
        })
    }

    /// The one width a run without evidence loads a screen at.
    pub fn discovery_width(&self) -> u32 {
        self.widths.iter().next_back().copied().unwrap_or(0)
    }

    /// Completes a queued case with the mocks and the overlay mode every case of the run gets.
    pub fn prepare_case(&self, case: &mut Value) {
        apply_generated(case, &self.analysis["autoMocks"]);
        prune_route_mismatched_screen_assertion(case);
        if self.compiler_overlays {
            case["discoverOverlays"] = json!(false);
        }
    }
}

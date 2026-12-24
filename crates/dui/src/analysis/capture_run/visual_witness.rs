//! Proves by image comparison that a slot change reached the screen when no branch reports it.

use super::run_inputs::SlotValues;
use dui_core::verification::slot_witness;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The scenario's unmodified captures and the slots that visibly changed them. This corroborates
/// UI states without a JSX branch, such as a CSS theme or an i18n dictionary lookup.
#[derive(Default)]
pub(super) struct VisualWitness {
    scenario: Option<String>,
    baselines: BTreeMap<(Option<String>, u32), Baseline>,
    proven_slots: BTreeSet<String>,
}

struct Baseline {
    image_hash: String,
    slots: SlotValues,
}

impl VisualWitness {
    /// Forgets the previous scenario, unless a recheck returns to the same one.
    pub fn enter_scenario(&mut self, name: &str) {
        if self.scenario.as_deref() != Some(name) {
            self.baselines.clear();
            self.proven_slots.clear();
            self.scenario = Some(name.to_owned());
        }
    }

    pub fn record_baseline(
        &mut self,
        locale: Option<&str>,
        width: u32,
        image_hash: &str,
        slots: &serde_json::Map<String, Value>,
    ) {
        self.baselines.insert(
            (locale.map(str::to_owned), width),
            Baseline {
                image_hash: image_hash.to_owned(),
                slots: slots.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            },
        );
    }

    /// Takes over what an earlier run proved about the only slot of a cached capture.
    pub fn recall(&mut self, row: &SlotValues, observation: &Value) {
        if row.len() == 1
            && let Some(witnesses) = observation["visualWitness"].as_object()
        {
            for (slot, kind) in witnesses {
                if kind.as_str() == Some("visible-change") {
                    self.proven_slots.insert(slot.clone());
                }
            }
        }
    }

    /// How each requested slot without a branch check shows in the capture, compared with the
    /// baseline of the same language and width.
    pub fn witness(
        &mut self,
        row: &SlotValues,
        checks: &Value,
        locale: Option<&str>,
        width: u32,
        image_hash: &str,
    ) -> BTreeMap<String, &'static str> {
        let mut witnessed = BTreeMap::new();
        let Some(baseline) = self.baselines.get(&(locale.map(str::to_owned), width)) else {
            return witnessed;
        };
        let checks = checks.as_array().map(Vec::as_slice).unwrap_or_default();
        for (slot, requested) in row {
            if checks.iter().any(|check| check["slot"] == *slot) {
                continue;
            }
            let kind = slot_witness(
                requested,
                baseline.slots.get(slot),
                image_hash,
                &baseline.image_hash,
            );
            // Several slots changed at once: the image does not say which one it shows.
            let kind = if row.len() == 1 {
                kind
            } else if self.proven_slots.contains(slot) {
                Some("proven-visual-slot")
            } else {
                kind.filter(|kind| *kind == "matches-unmodified-value")
            };
            let Some(kind) = kind else { continue };
            if kind == "visible-change" {
                self.proven_slots.insert(slot.clone());
            }
            witnessed.insert(slot.clone(), kind);
        }
        witnessed
    }
}

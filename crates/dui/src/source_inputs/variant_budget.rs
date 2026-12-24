//! Owns choosing which generated variants fit the state budget.

use super::mockable_slots::MockInput;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const MAX_MEASURED_CONTROL_VARIANTS: usize = 128;
const BASE_MOCK_VARIANTS: usize = 768;
const MOCK_VARIANTS_PER_COMPONENT: usize = 16;
pub(super) const HARD_MAX_MOCK_VARIANTS: usize = 1536;
pub(super) const MAX_OMITTED_DIAGNOSTIC_ENTRIES: usize = 512;

#[derive(Clone, Copy)]
pub(super) struct GeneratedVariantLimits {
    pub(super) measured_controls: usize,
    pub(super) base_mocks: usize,
    pub(super) per_component_mocks: usize,
    pub(super) hard_max_mocks: usize,
    pub(super) max_omitted_diagnostics: usize,
}

impl GeneratedVariantLimits {
    pub(super) const DEFAULT: Self = Self {
        measured_controls: MAX_MEASURED_CONTROL_VARIANTS,
        base_mocks: BASE_MOCK_VARIANTS,
        per_component_mocks: MOCK_VARIANTS_PER_COMPONENT,
        hard_max_mocks: HARD_MAX_MOCK_VARIANTS,
        max_omitted_diagnostics: MAX_OMITTED_DIAGNOSTIC_ENTRIES,
    };

    fn hard_max(&self) -> usize {
        self.hard_max_mocks.max(self.base_mocks)
    }
}

/// One possible value of one input, before the budget decides whether it becomes a state.
pub(super) struct PendingVariant<'a> {
    pub(super) input: &'a MockInput,
    pub(super) variant: String,
    pub(super) value: Value,
    /// Whether the value was representable before the richer compiler coverage. Such variants
    /// are existing review evidence that others can never displace.
    pub(super) legacy: bool,
}

impl PendingVariant<'_> {
    fn is_measured(&self) -> bool {
        self.input.measured_control.is_some()
    }

    /// The readable part of the state's name.
    pub(super) fn label(&self) -> String {
        format!(
            "{}.{}={}",
            self.input.component_name, self.input.slot_name, self.variant
        )
    }

    pub(super) fn uniqueness_key(&self) -> String {
        format!("{}={}", self.input.slot_id, self.variant)
    }

    fn omitted_entry(&self, state: String) -> Value {
        let (category, reason) = match (self.is_measured(), self.legacy) {
            (true, _) => ("measured-control", "measured-control-budget-exceeded"),
            (false, true) => ("mock-legacy", "mock-budget-exceeded"),
            (false, false) => ("mock-enriched", "mock-budget-exceeded"),
        };
        json!({
            "state": state,
            "slot": self.input.slot_id,
            "component": self.input.component_id,
            "category": category,
            "reason": reason,
        })
    }
}

/// The variants that become states and the ones the budget leaves out, most important first.
pub(super) struct VariantSelection<'a> {
    limits: GeneratedVariantLimits,
    mock_components: usize,
    mock_budget: usize,
    pub(super) kept: Vec<PendingVariant<'a>>,
    pub(super) omitted: Vec<PendingVariant<'a>>,
}

impl<'a> VariantSelection<'a> {
    pub(super) fn choose(
        variants: Vec<PendingVariant<'a>>,
        limits: GeneratedVariantLimits,
    ) -> Self {
        let (mut measured, mocks): (Vec<_>, Vec<_>) =
            variants.into_iter().partition(PendingVariant::is_measured);
        measured.sort_by_key(|variant| !variant.legacy);
        let mock_components = mocks
            .iter()
            .map(|variant| variant.input.component_id.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        let mock_budget = mock_components
            .saturating_mul(limits.per_component_mocks)
            .clamp(limits.base_mocks, limits.hard_max());
        let (legacy, enriched): (Vec<_>, Vec<_>) =
            mocks.into_iter().partition(|variant| variant.legacy);

        let (mut kept, mut omitted) = select_fair_variants(measured, limits.measured_controls);
        let (kept_legacy, omitted_legacy) = select_fair_variants(legacy, mock_budget);
        let (kept_enriched, omitted_enriched) =
            select_fair_variants(enriched, mock_budget.saturating_sub(kept_legacy.len()));
        kept.extend(kept_legacy.into_iter().chain(kept_enriched));
        omitted.extend(omitted_legacy.into_iter().chain(omitted_enriched));
        Self {
            limits,
            mock_components,
            mock_budget,
            kept,
            omitted,
        }
    }

    /// Says what the budget left out. `omitted_name` names each omitted variant's state.
    pub(super) fn diagnostics(
        &self,
        declared: usize,
        mut omitted_name: impl FnMut(&PendingVariant<'_>) -> String,
    ) -> Option<Value> {
        if self.omitted.is_empty() {
            return None;
        }
        let measured = |variants: &[PendingVariant<'_>]| {
            variants
                .iter()
                .filter(|variant| variant.is_measured())
                .count()
        };
        let (kept, omitted) = (self.kept.len(), self.omitted.len());
        let (measured_kept, measured_omitted) = (measured(&self.kept), measured(&self.omitted));
        let listed: Vec<Value> = self
            .omitted
            .iter()
            .take(self.limits.max_omitted_diagnostics)
            .map(|variant| variant.omitted_entry(omitted_name(variant)))
            .collect();
        Some(json!({
            "truncated": true,
            "code": "generated-state-budget-exceeded",
            "message": format!(
                "{omitted} generated state variant{} omitted due to bounded state budget ({kept}/{} kept)",
                if omitted == 1 { "" } else { "s" },
                kept + omitted
            ),
            "budget": {
                "measuredControls": self.limits.measured_controls,
                "mocks": self.mock_budget,
                "baseMocks": self.limits.base_mocks,
                "perComponentMocks": self.limits.per_component_mocks,
                "hardMaxMocks": self.limits.hard_max(),
                "mockComponents": self.mock_components,
            },
            "counts": {
                "declared": declared,
                "measuredControlsKept": measured_kept,
                "measuredControlsOmitted": measured_omitted,
                "mocksKept": kept - measured_kept,
                "mocksOmitted": omitted - measured_omitted,
                "generatedKept": kept,
                "generatedOmitted": omitted,
            },
            "omitted": listed,
            "omittedUnlistedCount": omitted.saturating_sub(self.limits.max_omitted_diagnostics),
        }))
    }
}

/// Takes one variant of each component in turn until the limit is reached. Both lists keep the
/// order of the candidates.
fn select_fair_variants(
    candidates: Vec<PendingVariant<'_>>,
    limit: usize,
) -> (Vec<PendingVariant<'_>>, Vec<PendingVariant<'_>>) {
    if candidates.len() <= limit {
        return (candidates, Vec::new());
    }
    if limit == 0 {
        return (Vec::new(), candidates);
    }
    let mut bucket_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut buckets: Vec<Vec<usize>> = Vec::new();
    for (idx, item) in candidates.iter().enumerate() {
        let bucket = match bucket_index.get(&item.input.component_id).copied() {
            Some(existing) => existing,
            None => {
                let next = buckets.len();
                bucket_index.insert(item.input.component_id.clone(), next);
                buckets.push(Vec::new());
                next
            }
        };
        buckets[bucket].push(idx);
    }
    let mut cursors = vec![0usize; buckets.len()];
    let mut chosen = vec![false; candidates.len()];
    let mut taken = 0usize;
    while taken < limit {
        let mut progressed = false;
        for (bucket, indices) in buckets.iter().enumerate() {
            let cursor = cursors[bucket];
            if cursor < indices.len() {
                chosen[indices[cursor]] = true;
                cursors[bucket] = cursor + 1;
                taken += 1;
                progressed = true;
                if taken == limit {
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    let mut kept = Vec::with_capacity(taken);
    let mut omitted = Vec::with_capacity(candidates.len().saturating_sub(taken));
    for (idx, item) in candidates.into_iter().enumerate() {
        if chosen[idx] {
            kept.push(item);
        } else {
            omitted.push(item);
        }
    }
    (kept, omitted)
}

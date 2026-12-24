//! Owns generating review states from mocked slot values.

use super::{
    default_state::add_measured_defaults,
    mockable_slots::{MockInput, mock_inputs},
    reachability::reachable_components,
    shape_values::{canonical_json, canonical_representative_value, shape_variants, variant_label},
    type_queries::{TYPE_QUERY_BUDGET, mock_candidates},
    variant_budget::{GeneratedVariantLimits, PendingVariant, VariantSelection},
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// The state names in use.
#[derive(Clone)]
struct StateNames(BTreeSet<String>);

impl StateNames {
    /// A `mock:` name for `base`; when it is taken, a hash of `uniqueness_key` tells them apart.
    fn claim(&mut self, base: &str, uniqueness_key: &str) -> String {
        let mut clean: String = base
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        while clean.contains("--") {
            clean = clean.replace("--", "-");
        }
        let mut name = format!("mock:{}", clean.trim_matches('-'));
        if self.0.contains(&name) {
            let digest = format!("{:x}", Sha256::digest(uniqueness_key.as_bytes()));
            name = format!("{name}-{}", &digest[..8]);
        }
        self.0.insert(name.clone());
        name
    }

    fn claim_variant(&mut self, variant: &PendingVariant<'_>) -> String {
        self.claim(&variant.label(), &variant.uniqueness_key())
    }

    /// Uses `name` itself if it is free.
    fn claim_exact(&mut self, name: &str) -> String {
        if self.0.insert(name.to_owned()) {
            name.to_owned()
        } else {
            self.claim(name, name)
        }
    }
}

/// Slot values with where each one comes from.
#[derive(Clone, Default)]
struct SlotValues {
    slots: Map<String, Value>,
    provenance: Map<String, Value>,
}

impl SlotValues {
    fn insert(&mut self, slot: &str, value: Value, provenance: String) {
        self.slots.insert(slot.to_owned(), value);
        self.provenance.insert(slot.to_owned(), json!(provenance));
    }

    fn into_state(self) -> Value {
        json!({
            "slots": self.slots,
            "provenance": { "slots": self.provenance },
        })
    }
}

/// What the mockable inputs of a model offer for review states.
#[derive(Default)]
struct Candidates<'a> {
    variants: Vec<PendingVariant<'a>>,
    /// One value per slot for states that combine a whole screen.
    representatives: BTreeMap<&'a str, (&'a MockInput, Value)>,
    measured_controls: Vec<&'a MockInput>,
}

impl<'a> Candidates<'a> {
    fn collect(
        model: &SourceModel,
        inputs: &'a [MockInput],
        protected_slots: &BTreeSet<String>,
    ) -> Self {
        let legacy_queries: BTreeSet<String> = mock_candidates(model, true)
            .into_iter()
            .take(TYPE_QUERY_BUDGET)
            .map(|(_, slot)| slot)
            .collect();
        let mut candidates = Self::default();
        for input in inputs {
            // Measured derivations follow their controlling finite input. They are not
            // independent reviewer choices, and numeric measurements themselves never gain
            // invented values.
            let is_derived = input.measurement && input.measured_control.is_none();
            if is_derived || protected_slots.contains(&input.slot_id) {
                continue;
            }
            if let Some(value) = canonical_representative_value(&input.shape, &input.slot_name) {
                candidates
                    .representatives
                    .insert(&input.slot_id, (input, value));
            }
            // A proven first client value remains authoritative for a first visit. It is still
            // available to combined review states, but no single-input mock pretends it is the
            // first-render value.
            if input.first_visit && !input.environment_conditional_first_visit {
                continue;
            }
            if input.measured_control.is_some() {
                candidates.measured_controls.push(input);
            }
            let legacy_query =
                input.legacy_compiler_evidence && legacy_queries.contains(&input.slot_id);
            candidates.variants.extend(variants_of(input, legacy_query));
        }
        candidates
    }
}

/// The single-input variants of a slot. With `legacy_query` the compiler already answered for it
/// in the older query budget; otherwise only values the syntax alone represents are legacy.
fn variants_of(input: &MockInput, legacy_query: bool) -> Vec<PendingVariant<'_>> {
    let variants = match &input.measured_control {
        Some(domain) => domain
            .values()
            .iter()
            .map(|value| (variant_label(value, "value"), value.clone()))
            .collect(),
        None => shape_variants(&input.shape, &input.slot_name, 0),
    };
    let syntax_values: BTreeSet<String> = if legacy_query || variants.is_empty() {
        BTreeSet::new()
    } else {
        shape_variants(&input.syntax_shape, &input.slot_name, 0)
            .into_iter()
            .map(|(_, value)| canonical_json(&value))
            .collect()
    };
    variants
        .into_iter()
        .map(|(variant, value)| PendingVariant {
            input,
            variant,
            legacy: legacy_query || syntax_values.contains(&canonical_json(&value)),
            value,
        })
        .collect()
}

/// Add deterministic type-derived mock states. They are separate explicit states: the
/// project default and the first-visit layer are never rewritten. `dui-expand` layers a
/// `mock:` state over the same default base so a mock cannot drop default structure.
pub(super) fn add_mock_states(inputs: &mut Value, model: &SourceModel, oracle: Option<&Value>) {
    add_mock_states_with_limits(inputs, model, oracle, GeneratedVariantLimits::DEFAULT);
}

fn add_mock_states_with_limits(
    inputs: &mut Value,
    model: &SourceModel,
    oracle: Option<&Value>,
    limits: GeneratedVariantLimits,
) {
    let declared_default = inputs
        .get("defaultState")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut) else {
        return;
    };
    let declared_count = states.len();
    let mut names = StateNames(states.keys().cloned().collect());
    let mockable = mock_inputs(model, oracle);
    let candidates = Candidates::collect(
        model,
        &mockable,
        &protected_slots(states, declared_default.as_deref()),
    );
    let selection = VariantSelection::choose(candidates.variants, limits);
    let (first, last) = add_single_input_states(states, &mut names, &selection.kept);
    let mut omitted_names = names.clone();
    let diagnostics = selection.diagnostics(declared_count, |variant| {
        omitted_names.claim_variant(variant)
    });
    add_measured_defaults(states, model, &candidates.measured_controls);
    add_screen_states(
        states,
        &mut names,
        model,
        &candidates.representatives,
        &candidates.measured_controls,
    );
    for (name, values) in [("mock:combined-first", first), ("mock:combined-last", last)] {
        if !values.slots.is_empty() {
            states.insert(names.claim_exact(name), values.into_state());
        }
    }
    if let Some(diagnostics) = diagnostics {
        inputs["diagnostics"] = diagnostics;
    }
}

/// Slots that the default states already set.
fn protected_slots(
    states: &Map<String, Value>,
    declared_default: Option<&str>,
) -> BTreeSet<String> {
    states
        .iter()
        .filter(|(name, _)| name.as_str() == "default" || declared_default == Some(name.as_str()))
        .filter_map(|(_, state)| state.get("slots").and_then(Value::as_object))
        .flat_map(|slots| slots.keys().cloned())
        .collect()
}

/// Adds one state per variant. Returns the first and the last value of every slot.
fn add_single_input_states(
    states: &mut Map<String, Value>,
    names: &mut StateNames,
    variants: &[PendingVariant<'_>],
) -> (SlotValues, SlotValues) {
    let mut by_slot: BTreeMap<&str, (&PendingVariant<'_>, &PendingVariant<'_>)> = BTreeMap::new();
    for variant in variants {
        let mut values = SlotValues::default();
        values.insert(
            &variant.input.slot_id,
            variant.value.clone(),
            variant.input.provenance(),
        );
        states.insert(names.claim_variant(variant), values.into_state());
        by_slot
            .entry(&variant.input.slot_id)
            .and_modify(|(_, last)| *last = variant)
            .or_insert((variant, variant));
    }
    let (mut first, mut last) = (SlotValues::default(), SlotValues::default());
    for (slot, (first_variant, last_variant)) in by_slot {
        for (values, variant) in [(&mut first, first_variant), (&mut last, last_variant)] {
            values.insert(slot, variant.value.clone(), variant.input.provenance());
        }
    }
    (first, last)
}

/// Adds a state per screen that gives every reachable input its representative value, and one
/// more for each value of each measured control on that screen.
fn add_screen_states(
    states: &mut Map<String, Value>,
    names: &mut StateNames,
    model: &SourceModel,
    representatives: &BTreeMap<&str, (&MockInput, Value)>,
    measured_controls: &[&MockInput],
) {
    for screen in &model.screens {
        let reachable = reachable_components(model, &screen.component);
        let mut screen_values = SlotValues::default();
        for (slot, (input, value)) in representatives {
            if reachable.contains(&input.component_id) {
                screen_values.insert(slot, value.clone(), input.provenance());
            }
        }
        if screen_values.slots.is_empty() {
            continue;
        }
        let name = names.claim(
            &format!("combined-{}", screen.name),
            &format!("combined-screen:{}", screen.id),
        );
        states.insert(name, screen_values.clone().into_state());
        for input in measured_controls {
            if !reachable.contains(&input.component_id) {
                continue;
            }
            let domain = input.measured_control.iter();
            for value in domain.flat_map(|domain| domain.values()) {
                let variant = variant_label(value, "value");
                let name = names.claim(
                    &format!(
                        "combined-{}-{}.{}-{variant}",
                        screen.name, input.component_name, input.slot_name
                    ),
                    &format!("combined-screen:{}:{}={variant}", screen.id, input.slot_id),
                );
                let mut values = screen_values.clone();
                values.insert(&input.slot_id, value.clone(), input.provenance());
                states.insert(name, values.into_state());
            }
        }
    }
}

#[cfg(test)]
mod tests;

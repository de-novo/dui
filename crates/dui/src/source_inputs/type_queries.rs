//! Owns which slots the compiler is asked about.

use super::reachability::screen_component_depths;
use dui_core::source_model::{Expr, SlotKind, SourceModel};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn expr_statically_simple(expr: &Expr) -> bool {
    match expr {
        Expr::Literal { .. } | Expr::Undefined => true,
        Expr::Array { items } => items.iter().all(expr_statically_simple),
        Expr::Object { properties } => properties.values().all(expr_statically_simple),
        Expr::Slot { path, .. } => path.is_empty(),
        _ => false,
    }
}

/// Runtime-owned slots whose values can be controlled as input evidence. Props are
/// intentionally excluded: they are component API values normally bound by the parent;
/// runtime reads are external/query/route/store/context/local slots.
pub(super) fn mock_candidates(
    model: &SourceModel,
    include_first_visit: bool,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for component in &model.components {
        for slot in &component.slots {
            let runtime_kind = matches!(
                slot.kind,
                SlotKind::External
                    | SlotKind::Query
                    | SlotKind::Route
                    | SlotKind::Store
                    | SlotKind::Context
                    | SlotKind::Local
            );
            if !runtime_kind
                || (!include_first_visit && slot.first_visit.is_some())
                || slot.name == "t"
                || slot.name == "locale"
                || slot.name.starts_with('$')
            {
                continue;
            }
            let runtime_read = slot.kind == SlotKind::Query
                || slot.kind == SlotKind::Route
                || slot.measurement.is_some()
                || slot
                    .initial
                    .as_ref()
                    .is_none_or(|initial| !expr_statically_simple(initial));
            if runtime_read {
                out.push((component.id.clone(), slot.id.clone()));
            }
        }
    }
    let depths = screen_component_depths(model);
    out.sort_by(|left, right| {
        depths
            .get(&left.0)
            .copied()
            .unwrap_or(999)
            .cmp(&depths.get(&right.0).copied().unwrap_or(999))
            .then(left.0.cmp(&right.0))
            .then(left.1.cmp(&right.1))
    });
    out.dedup();
    out
}

pub(crate) const TYPE_QUERY_BUDGET: usize = 384;

pub(crate) fn type_queries(model: &SourceModel) -> Vec<Value> {
    let slots: BTreeMap<&str, &dui_core::source_model::Slot> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| (slot.id.as_str(), slot)))
        .collect();
    let mut queries = Vec::new();
    for (_, slot_id) in mock_candidates(model, true) {
        if let Some(slot) = slots.get(slot_id.as_str()) {
            queries.push(json!({
                "id": slot.id,
                "name": slot.name,
                "slotKind": slot.kind,
                "file": slot.location.file,
                "start": slot.location.start,
                "end": slot.location.end,
                "anyKind": true,
            }));
        }
    }
    queries.truncate(TYPE_QUERY_BUDGET);
    queries
}

pub(crate) const SEMANTIC_TYPE_QUERY_BUDGET: usize = 1024;

/// Batched semantic-overlay queries. Runtime-input candidates come first so the legacy
/// input-mock coverage is preserved; every remaining slot, props included, fills the rest
/// of the bounded batch in deterministic model order.
pub(crate) fn semantic_type_queries(model: &SourceModel) -> Vec<Value> {
    let mut out = type_queries(model);
    let mut have: BTreeSet<String> = out
        .iter()
        .filter_map(|query| query.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    for component in &model.components {
        for slot in &component.slots {
            if slot.name.starts_with('$') {
                continue;
            }
            if have.insert(slot.id.clone()) {
                out.push(json!({
                    "id": slot.id,
                    "name": slot.name,
                    "slotKind": slot.kind,
                    "file": slot.location.file,
                    "start": slot.location.start,
                    "end": slot.location.end,
                    "anyKind": true,
                }));
            }
        }
    }
    out.truncate(SEMANTIC_TYPE_QUERY_BUDGET);
    out
}

#[cfg(test)]
mod tests {
    use super::semantic_type_queries;
    use dui_core::source_model::SourceModel;

    #[test]
    fn semantic_queries_skip_internal_slots_and_carry_binding_metadata() {
        let model: SourceModel = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let queries = semantic_type_queries(&model);
        assert!(!queries.is_empty());
        assert!(
            queries.iter().all(|query| !query["id"]
                .as_str()
                .is_some_and(|id| id.ends_with(".$previewLocale"))),
            "internal preview context slots must not consume the compiler query budget"
        );
        assert!(
            queries
                .iter()
                .all(|query| query.get("name").is_some() && query.get("slotKind").is_some()),
            "the service needs the public slot name and kind to interpret broad binding positions"
        );
    }
}

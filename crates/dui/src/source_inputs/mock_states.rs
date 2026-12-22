//! Owns generating review states from mocked slot values.

use super::{
    default_state::{location_label, partial_json},
    mockable_slots::mock_inputs,
    reachability::reachable_components,
    shape_values::{canonical_json, combined_representative, shape_variants, variant_label},
    type_queries::{TYPE_QUERY_BUDGET, mock_candidates},
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn state_name(base: &str, used: &mut BTreeSet<String>, uniqueness_key: &str) -> String {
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
    let clean = clean.trim_matches('-');
    let mut name = format!("mock:{clean}");
    if used.contains(&name) {
        use sha2::{Digest, Sha256};
        let digest = format!("{:x}", Sha256::digest(uniqueness_key.as_bytes()));
        name = format!("{name}-{}", &digest[..8]);
    }
    used.insert(name.clone());
    name
}

pub(crate) const MAX_MEASURED_CONTROL_VARIANTS: usize = 128;
pub(crate) const BASE_MOCK_VARIANTS: usize = 768;
pub(crate) const MOCK_VARIANTS_PER_COMPONENT: usize = 16;
pub(crate) const HARD_MAX_MOCK_VARIANTS: usize = 1536;
pub(crate) const MAX_OMITTED_DIAGNOSTIC_ENTRIES: usize = 512;

#[derive(Clone, Copy, Debug)]
struct GeneratedVariantLimits {
    measured_controls: usize,
    base_mocks: usize,
    per_component_mocks: usize,
    hard_max_mocks: usize,
    max_omitted_diagnostics: usize,
}

impl GeneratedVariantLimits {
    const DEFAULT: Self = Self {
        measured_controls: MAX_MEASURED_CONTROL_VARIANTS,
        base_mocks: BASE_MOCK_VARIANTS,
        per_component_mocks: MOCK_VARIANTS_PER_COMPONENT,
        hard_max_mocks: HARD_MAX_MOCK_VARIANTS,
        max_omitted_diagnostics: MAX_OMITTED_DIAGNOSTIC_ENTRIES,
    };
}

#[derive(Clone, Debug)]
struct PendingVariant {
    component_id: String,
    component_name: String,
    slot_name: String,
    slot_id: String,
    variant: String,
    value: Value,
    provenance: String,
    category: &'static str,
    omission_reason: &'static str,
}

fn select_fair_variants(
    candidates: Vec<PendingVariant>,
    limit: usize,
) -> (Vec<PendingVariant>, Vec<PendingVariant>) {
    if candidates.len() <= limit {
        return (candidates, Vec::new());
    }
    if limit == 0 {
        return (Vec::new(), candidates);
    }
    let mut bucket_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut buckets: Vec<Vec<usize>> = Vec::new();
    for (idx, item) in candidates.iter().enumerate() {
        let bucket = match bucket_index.get(&item.component_id).copied() {
            Some(existing) => existing,
            None => {
                let next = buckets.len();
                bucket_index.insert(item.component_id.clone(), next);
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
    let mut used: BTreeSet<String> = states.keys().cloned().collect();
    let declared_default = declared_default.as_deref();
    let protected_slots: BTreeSet<String> = states
        .iter()
        .filter(|(name, _)| name.as_str() == "default" || declared_default == Some(name.as_str()))
        .filter_map(|(_, state)| state.get("slots").and_then(Value::as_object))
        .flat_map(|slots| slots.keys().cloned())
        .collect();
    let mut generated: Vec<(String, String, Value, String)> = Vec::new();
    let mut representatives: Vec<(String, String, Value, String)> = Vec::new();
    let mut measured_controls = Vec::new();
    // Inputs in the legacy 384-query budget, and inputs already representable from syntax,
    // are existing review evidence. Variants that only richer compiler coverage makes
    // representable are strictly lower priority and can never displace them under the cap.
    let legacy_type_query_slots: BTreeSet<String> = mock_candidates(model, true)
        .into_iter()
        .take(TYPE_QUERY_BUDGET)
        .map(|(_, slot)| slot)
        .collect();
    let mut measured_legacy: Vec<PendingVariant> = Vec::new();
    let mut measured_enriched: Vec<PendingVariant> = Vec::new();
    let mut legacy_variants: Vec<PendingVariant> = Vec::new();
    let mut enriched_variants: Vec<PendingVariant> = Vec::new();
    let mock_inputs = mock_inputs(model, oracle);
    for input in &mock_inputs {
        if protected_slots.contains(&input.slot_id) {
            continue;
        }
        if input.measurement && input.measured_control.is_none() {
            // Measured derivations follow their controlling finite input. They are not
            // independent reviewer choices, and numeric measurements themselves never gain
            // invented values.
            continue;
        }
        let provenance = if input.measurement {
            format!(
                "measured: type {} at {}:{}",
                input.type_name, input.location.file, input.location.line
            )
        } else {
            format!(
                "mock: type {} at {}:{}",
                input.type_name, input.location.file, input.location.line
            )
        };
        if let Some(value) = combined_representative(&input.shape, &input.slot_name) {
            representatives.push((
                input.component_id.clone(),
                input.slot_id.clone(),
                value,
                provenance.clone(),
            ));
        }
        if input.first_visit && !input.environment_conditional_first_visit {
            // A proven first client value remains authoritative for a first visit. It is still
            // available to combined review states, but no single-input mock pretends it is the
            // first-render value.
            continue;
        }
        let variants = if let Some(domain) = &input.measured_control {
            measured_controls.push((input, domain));
            domain
                .values()
                .iter()
                .map(|value| (variant_label(value, "value"), value.clone()))
                .collect::<Vec<_>>()
        } else {
            shape_variants(&input.shape, &input.slot_name, 0)
        };
        if variants.is_empty() {
            continue;
        }
        let legacy_query =
            legacy_type_query_slots.contains(&input.slot_id) && input.legacy_compiler_evidence;
        let syntax_values: BTreeSet<String> = if legacy_query {
            BTreeSet::new()
        } else {
            shape_variants(&input.syntax_shape, &input.slot_name, 0)
                .into_iter()
                .map(|(_, value)| canonical_json(&value))
                .collect()
        };
        for (variant, value) in variants {
            let is_legacy = legacy_query || syntax_values.contains(&canonical_json(&value));
            let is_measured = input.measured_control.is_some();
            let row = PendingVariant {
                component_id: input.component_id.clone(),
                component_name: input.component_name.clone(),
                slot_name: input.slot_name.clone(),
                slot_id: input.slot_id.clone(),
                variant,
                value,
                provenance: provenance.clone(),
                category: if is_measured {
                    "measured-control"
                } else if is_legacy {
                    "mock-legacy"
                } else {
                    "mock-enriched"
                },
                omission_reason: if is_measured {
                    "measured-control-budget-exceeded"
                } else {
                    "mock-budget-exceeded"
                },
            };
            if is_measured {
                if is_legacy {
                    measured_legacy.push(row);
                } else {
                    measured_enriched.push(row);
                }
            } else if is_legacy {
                legacy_variants.push(row);
            } else {
                enriched_variants.push(row);
            }
        }
    }
    let mock_component_count = legacy_variants
        .iter()
        .chain(enriched_variants.iter())
        .map(|item| item.component_id.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let hard_max_mocks = limits.hard_max_mocks.max(limits.base_mocks);
    let mock_budget = mock_component_count
        .saturating_mul(limits.per_component_mocks)
        .clamp(limits.base_mocks, hard_max_mocks);
    let measured_candidates: Vec<PendingVariant> = measured_legacy
        .into_iter()
        .chain(measured_enriched)
        .collect();
    let (kept_measured, omitted_measured) =
        select_fair_variants(measured_candidates, limits.measured_controls);
    let (kept_legacy_mocks, omitted_legacy_mocks) =
        select_fair_variants(legacy_variants, mock_budget);
    let remaining_mock_budget = mock_budget.saturating_sub(kept_legacy_mocks.len());
    let (kept_enriched_mocks, omitted_enriched_mocks) =
        select_fair_variants(enriched_variants, remaining_mock_budget);
    let kept_measured_count = kept_measured.len();
    let kept_mocks_count = kept_legacy_mocks.len() + kept_enriched_mocks.len();
    let omitted_measured_count = omitted_measured.len();
    let omitted_mocks_count = omitted_legacy_mocks.len() + omitted_enriched_mocks.len();
    for item in kept_measured
        .into_iter()
        .chain(kept_legacy_mocks)
        .chain(kept_enriched_mocks)
    {
        let base = format!(
            "{}.{}={}",
            item.component_name, item.slot_name, item.variant
        );
        let name = state_name(
            &base,
            &mut used,
            &format!("{}={}", item.slot_id, item.variant),
        );
        generated.push((name, item.slot_id, item.value, item.provenance));
    }
    let total_omitted = omitted_measured_count + omitted_mocks_count;
    let mut omitted_entries = Vec::new();
    if total_omitted > 0 {
        let mut omitted_used = used.clone();
        for item in omitted_measured
            .into_iter()
            .chain(omitted_legacy_mocks)
            .chain(omitted_enriched_mocks)
        {
            let base = format!(
                "{}.{}={}",
                item.component_name, item.slot_name, item.variant
            );
            let name = state_name(
                &base,
                &mut omitted_used,
                &format!("{}={}", item.slot_id, item.variant),
            );
            if omitted_entries.len() < limits.max_omitted_diagnostics {
                omitted_entries.push(json!({
                    "state": name,
                    "slot": item.slot_id,
                    "component": item.component_id,
                    "category": item.category,
                    "reason": item.omission_reason,
                }));
            }
        }
    }
    let mut first_slots = Map::new();
    let mut first_provenance = Map::new();
    let mut last_slots = Map::new();
    let mut last_provenance = Map::new();
    let mut by_slot: BTreeMap<String, Vec<(String, Value, String)>> = BTreeMap::new();
    for (state, slot, value, provenance) in generated {
        let mut entry = Map::new();
        entry.insert("slots".into(), json!({ slot.clone(): value.clone() }));
        entry.insert(
            "provenance".into(),
            json!({ "slots": { slot.clone(): provenance.clone() } }),
        );
        states.insert(state.clone(), Value::Object(entry));
        by_slot
            .entry(slot)
            .or_default()
            .push((state, value, provenance));
    }
    for (slot, rows) in &by_slot {
        if let Some((_, value, provenance)) = rows.first() {
            first_slots.insert(slot.clone(), value.clone());
            first_provenance.insert(slot.clone(), json!(provenance));
        }
        if let Some((_, value, provenance)) = rows.last() {
            last_slots.insert(slot.clone(), value.clone());
            last_provenance.insert(slot.clone(), json!(provenance));
        }
    }
    let mut reps_by_slot: BTreeMap<String, (String, Value, String)> = BTreeMap::new();
    for (component, slot, value, provenance) in representatives {
        reps_by_slot.insert(slot, (component, value, provenance));
    }
    if !measured_controls.is_empty() {
        let mut additions = Vec::new();
        for (input, domain) in &measured_controls {
            let Some(slot) = model
                .components
                .iter()
                .flat_map(|component| component.slots.iter())
                .find(|slot| slot.id == input.slot_id)
            else {
                continue;
            };
            let Some(expr) = slot
                .measurement
                .as_ref()
                .and_then(|measurement| measurement.first_render.as_ref())
            else {
                continue;
            };
            let Some(value) = partial_json(expr) else {
                continue;
            };
            if domain.contains(&value) {
                additions.push((
                    input.slot_id.clone(),
                    value,
                    format!(
                        "default state: first-render measured value proven from project source at {}",
                        location_label(&slot.location)
                    ),
                ));
            }
        }
        if !additions.is_empty()
            && let Some(default_state) = states.get_mut("default").and_then(Value::as_object_mut)
        {
            for (slot, value, provenance_text) in additions {
                if let Some(slots) = default_state
                    .entry("slots".to_owned())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                {
                    slots.entry(slot.clone()).or_insert(value);
                }
                if let Some(slot_provenance) = default_state
                    .entry("provenance".to_owned())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .and_then(|provenance| {
                        provenance
                            .entry("slots".to_owned())
                            .or_insert_with(|| json!({}))
                            .as_object_mut()
                    })
                {
                    slot_provenance
                        .entry(slot)
                        .or_insert_with(|| json!(provenance_text));
                }
            }
        }
    }
    for screen in &model.screens {
        let reachable = reachable_components(model, &screen.component);
        let mut screen_slots = Map::new();
        let mut screen_provenance = Map::new();
        for (slot, (component, value, provenance)) in &reps_by_slot {
            if reachable.contains(component) {
                screen_slots.insert(slot.clone(), value.clone());
                screen_provenance.insert(slot.clone(), json!(provenance));
            }
        }
        if screen_slots.is_empty() {
            continue;
        }
        let name = state_name(
            &format!("combined-{}", screen.name),
            &mut used,
            &format!("combined-screen:{}", screen.id),
        );
        states.insert(
            name,
            json!({
                "slots": screen_slots.clone(),
                "provenance": { "slots": screen_provenance.clone() },
            }),
        );
        for (input, domain) in &measured_controls {
            if !reachable.contains(&input.component_id) {
                continue;
            }
            for value in domain.values() {
                let mut variant_slots = screen_slots.clone();
                let mut variant_provenance = screen_provenance.clone();
                variant_slots.insert(input.slot_id.clone(), value.clone());
                variant_provenance.insert(
                    input.slot_id.clone(),
                    json!(format!(
                        "measured: type {} at {}:{}",
                        input.type_name, input.location.file, input.location.line
                    )),
                );
                let variant = variant_label(value, "value");
                let variant_name = state_name(
                    &format!(
                        "combined-{}-{}.{}-{}",
                        screen.name, input.component_name, input.slot_name, variant
                    ),
                    &mut used,
                    &format!(
                        "combined-screen:{}:{}={}",
                        screen.id, input.slot_id, variant
                    ),
                );
                states.insert(
                    variant_name,
                    json!({
                        "slots": variant_slots,
                        "provenance": { "slots": variant_provenance },
                    }),
                );
            }
        }
    }

    if !first_slots.is_empty() {
        for (name, slots, provenance) in [
            ("mock:combined-first", first_slots, first_provenance),
            ("mock:combined-last", last_slots, last_provenance),
        ] {
            let mut unique = name.to_owned();
            if used.contains(&unique) {
                unique = state_name(name, &mut used, name);
            } else {
                used.insert(unique.clone());
            }
            states.insert(
                unique,
                json!({
                    "slots": slots,
                    "provenance": { "slots": provenance },
                }),
            );
        }
    }

    if total_omitted > 0 {
        let total_kept = kept_measured_count + kept_mocks_count;
        let omitted_unlisted = total_omitted.saturating_sub(omitted_entries.len());
        let message = format!(
            "{total_omitted} generated state variant{} omitted due to bounded state budget ({total_kept}/{} kept)",
            if total_omitted == 1 { "" } else { "s" },
            total_kept + total_omitted
        );
        inputs["diagnostics"] = json!({
            "truncated": true,
            "code": "generated-state-budget-exceeded",
            "message": message,
            "budget": {
                "measuredControls": limits.measured_controls,
                "mocks": mock_budget,
                "baseMocks": limits.base_mocks,
                "perComponentMocks": limits.per_component_mocks,
                "hardMaxMocks": hard_max_mocks,
                "mockComponents": mock_component_count,
            },
            "counts": {
                "declared": declared_count,
                "measuredControlsKept": kept_measured_count,
                "measuredControlsOmitted": omitted_measured_count,
                "mocksKept": kept_mocks_count,
                "mocksOmitted": omitted_mocks_count,
                "generatedKept": total_kept,
                "generatedOmitted": total_omitted,
            },
            "omitted": omitted_entries,
            "omittedUnlistedCount": omitted_unlisted,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GeneratedVariantLimits, HARD_MAX_MOCK_VARIANTS, MAX_OMITTED_DIAGNOSTIC_ENTRIES,
        add_mock_states_with_limits,
    };
    use crate::source_inputs::{
        configured_with_root_and_oracle,
        state_selection::{deterministic_state_names_for_route, ordered_state_names},
        type_queries::type_queries,
    };
    use dui_core::source_model::{Expr, SourceModel};
    use serde_json::{Value, json};
    use std::{fs, path::Path};

    #[test]
    fn measured_hook_with_compiled_first_visit_keeps_compiler_type_query() {
        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("App.tsx"),
            r#"
import {useLayoutEffect,useState} from 'react';
type PanelWidth = 'wide'|'medium'|'narrow'|'mobile';
function usePanelWidth(): PanelWidth {
  const [width,setWidth]=useState<PanelWidth>('wide');
  useLayoutEffect(()=>{
    const observer=new ResizeObserver((entries)=>{
      const px=entries[0].contentRect.width;
      setWidth(px >= 1200 ? 'wide' : px >= 900 ? 'medium' : px >= 640 ? 'narrow' : 'mobile');
    });
    observer.observe(document.documentElement);
    return ()=>observer.disconnect();
  },[]);
  return width;
}
export default function Panel(){
  const width=usePanelWidth();
  return <main data-width={width} />
}
"#,
        )
        .expect("app");
        let model =
            dui_lang_typescript::extract(dir.path(), Path::new("App.tsx")).expect("extract");
        let panel = model
            .components
            .iter()
            .find(|component| component.name == "Panel")
            .expect("Panel");
        let panel_id = panel.id.clone();
        let width = panel
            .slots
            .iter()
            .find(|slot| slot.name == "width")
            .expect("width slot");
        let width_id = width.id.clone();
        let location = serde_json::to_value(&width.location).expect("location json");
        let initial = serde_json::to_string(width.initial.as_ref().expect("compiled initial"))
            .expect("initial json");
        assert!(initial.contains("\"kind\":\"call\""), "{initial}");
        assert!(initial.contains("\"kind\":\"function\""), "{initial}");
        assert!(initial.contains("\"value\":\"wide\""), "{initial}");
        assert!(!initial.contains("\"kind\":\"opaque\""), "{initial}");
        assert_eq!(
            width
                .measurement
                .as_ref()
                .and_then(|measurement| measurement.first_render.as_ref()),
            Some(&Expr::Literal {
                value: json!("wide")
            })
        );
        let mut raw = serde_json::to_value(&model).expect("model json");
        raw["screens"] = json!([{
            "id":"route:/",
            "name":"Panel",
            "route":"/",
            "component":panel_id,
            "origin":"syntax",
            "location":location.clone(),
        }]);
        let noise_slots = (0..384)
            .map(|index| {
                json!({
                    "id":format!("src/noise.tsx#Noise.flag{index}"),
                    "name":format!("flag{index}"),
                    "kind":"external",
                    "type":{"kind":"boolean"},
                    "origin":"syntax",
                    "location":location.clone(),
                })
            })
            .collect::<Vec<_>>();
        raw["components"]
            .as_array_mut()
            .expect("components")
            .insert(
                0,
                json!({
                    "id":"src/noise.tsx#Noise",
                    "name":"Noise",
                    "location":location.clone(),
                    "slots":noise_slots,
                    "root":{
                        "kind":"element",
                        "id":"src/noise.tsx#Noise@0",
                        "tag":"main",
                        "children":[],
                        "location":location.clone(),
                    },
                }),
            );
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        assert!(
            type_queries(&model)
                .iter()
                .any(|query| query["id"] == json!(width_id)),
            "a measured slot remains runtime-controlled even when its first visit compiles"
        );
        let oracle = json!({"inputTypes":[{
            "id":width_id.clone(),
            "type":"PanelWidth",
            "shape":{"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]}
        }]});
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let state = &inputs["states"]["mock:Panel.width-mobile"];
        assert_eq!(state["slots"][width_id.as_str()], json!("mobile"));
        assert!(
            state["provenance"]["slots"][width_id.as_str()]
                .as_str()
                .expect("provenance")
                .starts_with("measured: type PanelWidth at App.tsx:")
        );
        assert_eq!(
            inputs["states"]["default"]["slots"][width_id.as_str()],
            json!("wide")
        );
    }

    #[test]
    fn measured_finite_domains_generate_controls_defaults_and_combined_variants() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let location = json!({"file":"src/shell.tsx","line":10,"column":3,"start":100,"end":110});
        raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":location.clone()}]);
        let login = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .find(|component| component["id"] == json!("src/routes/login.tsx#LoginPage"))
            .expect("LoginPage");
        let slots = login["slots"].as_array_mut().expect("slots");
        let shell_px = "src/routes/login.tsx#LoginPage.shellPx";
        let width = "src/routes/login.tsx#LoginPage.width";
        let mobile = "src/routes/login.tsx#LoginPage.mobile";
        slots.extend([
            json!({
                "id": shell_px,
                "name": "shellPx",
                "kind": "external",
                "type": {"kind":"unknown"},
                "measurement": {"kind":"element","firstRender":{"kind":"literal","value":null}},
                "origin": "syntax",
                "location": location.clone(),
            }),
            json!({
                "id": width,
                "name": "width",
                "kind": "external",
                "type": {"kind":"unknown"},
                "initial": {"kind":"literal","value":"wide"},
                "measurement": {"kind":"element","dependsOn":[shell_px],"firstRender":{"kind":"literal","value":"wide"}},
                "origin": "syntax",
                "location": location.clone(),
            }),
            json!({
                "id": mobile,
                "name": "mobile",
                "kind": "external",
                "type": {"kind":"boolean"},
                "measurement": {"kind":"element","dependsOn":[width],"firstRender":{"kind":"literal","value":false}},
                "origin": "syntax",
                "location": location.clone(),
            }),
        ]);
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let oracle = json!({"inputTypes":[
            {"id":shell_px,"type":"number | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},{"kind":"number"}
            ]}},
            {"id":width,"type":"PanelWidth","shape":{"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]}},
            {"id":mobile,"type":"boolean","shape":{"kind":"boolean"}}
        ]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        for variant in ["medium", "mobile", "narrow", "wide"] {
            let name = format!("mock:LoginPage.width-{variant}");
            assert_eq!(
                states[name.as_str()]["slots"][width],
                json!(variant),
                "{name} must control the finite measured width"
            );
            assert!(
                states[name.as_str()]["provenance"]["slots"][width]
                    .as_str()
                    .expect("provenance")
                    .starts_with("measured: type PanelWidth at src/shell.tsx:10")
            );
        }
        assert!(
            states
                .keys()
                .all(|name| !name.starts_with("mock:LoginPage.shellPx-")),
            "numeric element measurements must not gain invented control values"
        );
        assert!(
            states
                .keys()
                .all(|name| !name.starts_with("mock:LoginPage.mobile-")),
            "derived finite measurements must follow their controlling width input"
        );
        assert_eq!(inputs["states"]["default"]["slots"][width], json!("wide"));
        assert!(
            inputs["states"]["default"]["provenance"]["slots"][width]
                .as_str()
                .expect("default provenance")
                .starts_with("default state: first-render measured value")
        );
        let combined = states
            .get("mock:combined-Login-LoginPage.width-mobile")
            .expect("combined measured mobile variant");
        assert_eq!(combined["slots"][width], json!("mobile"));
        assert!(
            combined["provenance"]["slots"][width]
                .as_str()
                .expect("combined provenance")
                .starts_with("measured: type PanelWidth")
        );
        let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            inputs, again,
            "measured input generation must be deterministic"
        );
    }

    #[test]
    fn environment_conditional_first_visit_keeps_type_derived_mock_states() {
        let slot_id = "src/test.tsx#Page.ready";
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"src/test.tsx#Page",
                "name":"Page",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "slots":[{
                    "id":slot_id,
                    "name":"ready",
                    "kind":"external",
                    "type":{"kind":"unknown"},
                    "origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                    "firstVisit":{
                        "kind":"conditional",
                        "condition":{"kind":"binary","operator":"===","left":{"kind":"environment","fact":"resourceAvailability","resource":"script-url"},"right":{"kind":"literal","value":"failed"}},
                        "consequent":{"kind":"literal","value":false},
                        "alternate":{"kind":"opaque","text":"unproven load","reads":[]}
                    }
                }],
                "root":{"kind":"text","id":"src/test.tsx#Page@0","parts":[{"kind":"literal","value":"ready"}],"location":{"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3}}
            }]
        }))
        .expect("model");
        let oracle = json!({"inputTypes":[{
            "id":slot_id,
            "type":"boolean",
            "shape":{"kind":"boolean"}
        }]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .any(|state| state.starts_with("mock:Page.ready")),
            "an environment-selected first visit must not remove reviewer mock states"
        );
    }

    #[test]
    fn unproven_store_snapshots_keep_type_derived_mock_fallbacks() {
        let model: SourceModel = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let oracle = json!({"inputTypes":[{
            "id":slot_id,
            "type":"boolean",
            "shape":{"kind":"boolean"}
        }]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        assert_eq!(
            states["mock:LoginPage.session-false"]["slots"][slot_id],
            json!(false)
        );
        assert_eq!(
            states["mock:LoginPage.session-true"]["slots"][slot_id],
            json!(true)
        );
        assert!(
            states["mock:LoginPage.session-false"]["provenance"]["slots"][slot_id]
                .as_str()
                .expect("provenance")
                .starts_with("mock: type boolean at ")
        );
    }

    #[test]
    fn combined_screen_states_choose_nonempty_representatives_deterministically() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":raw["components"][0]["location"]}]);
        let session = "src/routes/login.tsx#LoginPage.session";
        let site_key = "src/routes/login.tsx#LoginPage.siteKey";
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let oracle = json!({"inputTypes":[
            {"id":session,"type":"Session | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},
                {"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}
            ]}},
            {"id":site_key,"type":"string | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},{"kind":"string"}
            ]}}
        ]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let state = inputs["states"]["mock:combined-Login"]
            .as_object()
            .expect("combined");
        assert_eq!(state["slots"][site_key], json!("mock siteKey"));
        assert_eq!(state["slots"][session]["email"], json!("mock email"));
        assert!(state["slots"][session].is_object());
        assert!(
            state["provenance"]["slots"][session]
                .as_str()
                .expect("provenance")
                .starts_with("mock: type Session | null")
        );
        let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert_eq!(inputs, again);
    }

    #[test]
    fn declared_and_default_values_are_not_overridden_by_generated_mocks() {
        let model: SourceModel = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let dir = tempfile::tempdir().expect("project");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        fs::write(
            dir.path().join("dui.json"),
            json!({
                "sourceInputs": {
                    "defaultState": "declared",
                    "states": {"declared": {"slots": {slot_id: {"email":"declared"}}}}
                }
            })
            .to_string(),
        )
        .expect("dui.json");
        let oracle = json!({"inputTypes":[{"id":slot_id,"type":"Session | null","shape":{"kind":"union","members":[{"kind":"literal","value":null},{"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}]}}]});
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        for (name, state) in inputs["states"].as_object().expect("states") {
            if name.starts_with("mock:") {
                assert!(
                    !state["slots"]
                        .as_object()
                        .is_some_and(|slots| slots.contains_key(slot_id)),
                    "{name} must not override declared input {slot_id}"
                );
            }
        }
    }

    #[test]
    fn measured_controls_reserve_own_budget_and_preserve_multi_component_mocks() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        let mut components = Vec::new();
        let mut screens = Vec::new();
        let mut oracle_rows = Vec::new();

        // Measured finite-domain control (4 variants) like Obora's shell width.
        let width_slot = "src/shell.tsx#Shell.width";
        components.push(json!({
            "id": "src/shell.tsx#Shell",
            "name": "Shell",
            "location": location.clone(),
            "slots": [{
                "id": width_slot,
                "name": "width",
                "kind": "external",
                "type": {"kind":"unknown"},
                "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                "origin": "syntax",
                "location": location.clone(),
            }],
            "root": {
                "kind": "element",
                "id": "src/shell.tsx#Shell@0",
                "tag": "main",
                "children": [],
                "location": location.clone(),
            }
        }));
        screens.push(json!({
            "id": "route:/",
            "name": "Shell",
            "route": "/",
            "component": "src/shell.tsx#Shell",
            "origin": "syntax",
            "location": location.clone(),
        }));
        oracle_rows.push(json!({
            "id": width_slot,
            "type": "PanelWidth",
            "shape": {"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]},
            "evidence": "checked",
            "targetIdentifier": true
        }));

        // 48 earlier components contributing 16 boolean-slot variants each (= 768 ordinary mocks).
        for comp_idx in 0..48usize {
            let comp_id = format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}");
            let slots = (0..8usize)
                .map(|slot_idx| {
                    json!({
                        "id": format!("{comp_id}.flag{slot_idx}"),
                        "name": format!("flag{slot_idx}"),
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    })
                })
                .collect::<Vec<_>>();
            components.push(json!({
                "id": comp_id,
                "name": format!("Comp{comp_idx:02}"),
                "location": location.clone(),
                "slots": slots,
                "root": {
                    "kind": "element",
                    "id": format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}@0"),
                    "tag": "div",
                    "children": [],
                    "location": location.clone(),
                }
            }));
        }

        // Tail components matching the four ordinary mocks dropped on Obora in #668.
        components.push(json!({
            "id": "src/list.tsx#ListLines",
            "name": "ListLines",
            "location": location.clone(),
            "slots": [{
                "id": "src/list.tsx#ListLines.grouped",
                "name": "grouped",
                "kind": "external",
                "type": {"kind":"array","item":{"kind":"string"}},
                "origin": "syntax",
                "location": location.clone(),
            }],
            "root": {
                "kind": "element",
                "id": "src/list.tsx#ListLines@0",
                "tag": "ul",
                "children": [],
                "location": location.clone(),
            }
        }));
        components.push(json!({
            "id": "src/list.tsx#ListRow",
            "name": "ListRow",
            "location": location.clone(),
            "slots": [
                {
                    "id": "src/list.tsx#ListRow.isSelected",
                    "name": "isSelected",
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                },
                {
                    "id": "src/list.tsx#ListRow.key",
                    "name": "key",
                    "kind": "external",
                    "type": {"kind":"string"},
                    "origin": "syntax",
                    "location": location.clone(),
                }
            ],
            "root": {
                "kind": "element",
                "id": "src/list.tsx#ListRow@0",
                "tag": "li",
                "children": [],
                "location": location.clone(),
            }
        }));

        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": screens,
            "components": components,
            "diagnostics": []
        }))
        .expect("model");
        let oracle = json!({"inputTypes": oracle_rows});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        for expected in [
            "mock:Shell.width-wide",
            "mock:Shell.width-medium",
            "mock:Shell.width-narrow",
            "mock:Shell.width-mobile",
            "mock:ListLines.grouped-many",
            "mock:ListRow.isSelected-true",
            "mock:ListRow.isSelected-false",
            "mock:ListRow.key-value",
        ] {
            assert!(
                states.contains_key(expected),
                "expected state {expected} to survive alongside measured controls"
            );
        }
        assert!(
            inputs.get("diagnostics").is_none(),
            "no truncation diagnostic should be emitted when all variants fit within budget"
        );
    }

    #[test]
    fn fair_budgeting_preserves_small_components_and_reports_truncation_diagnostics() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        // Giant component with 6 boolean slots (12 variants) followed by two small components
        // with 2 and 1 variants respectively (= 15 mock variants total), plus 3 measured controls.
        let giant_slots = (0..6usize)
            .map(|idx| {
                json!({
                    "id": format!("src/giant.tsx#Giant.flag{idx}"),
                    "name": format!("flag{idx}"),
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                })
            })
            .collect::<Vec<_>>();
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [],
            "components": [
                {
                    "id": "src/shell.tsx#Shell",
                    "name": "Shell",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/shell.tsx#Shell.mode",
                        "name": "mode",
                        "kind": "external",
                        "type": {"kind":"enum","values":["wide","narrow","mobile"]},
                        "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/shell.tsx#Shell@0","tag":"main","children":[],"location":location.clone()}
                },
                {
                    "id": "src/giant.tsx#Giant",
                    "name": "Giant",
                    "location": location.clone(),
                    "slots": giant_slots,
                    "root": {"kind":"element","id":"src/giant.tsx#Giant@0","tag":"div","children":[],"location":location.clone()}
                },
                {
                    "id": "src/row.tsx#ListRow",
                    "name": "ListRow",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/row.tsx#ListRow.isSelected",
                        "name": "isSelected",
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/row.tsx#ListRow@0","tag":"li","children":[],"location":location.clone()}
                },
                {
                    "id": "src/row.tsx#ListKey",
                    "name": "ListKey",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/row.tsx#ListKey.key",
                        "name": "key",
                        "kind": "external",
                        "type": {"kind":"string"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/row.tsx#ListKey@0","tag":"span","children":[],"location":location.clone()}
                }
            ],
            "diagnostics": []
        }))
        .expect("model");

        let tight_limits = GeneratedVariantLimits {
            measured_controls: 2,
            base_mocks: 8,
            per_component_mocks: 2,
            hard_max_mocks: 8,
            max_omitted_diagnostics: 5,
        };
        let mut inputs = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
        add_mock_states_with_limits(&mut inputs, &model, None, tight_limits);

        let states = inputs["states"].as_object().expect("states");
        // Small components keep all their variants via fair round-robin instead of being starved by Giant.
        for small in [
            "mock:ListRow.isSelected-false",
            "mock:ListRow.isSelected-true",
            "mock:ListKey.key-value",
        ] {
            assert!(
                states.contains_key(small),
                "small component variant {small} must not be starved by Giant"
            );
        }
        let diag = inputs["diagnostics"]
            .as_object()
            .expect("truncation diagnostics must be emitted");
        assert_eq!(diag["truncated"], json!(true));
        assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
        assert_eq!(diag["counts"]["declared"], json!(1));
        assert_eq!(diag["counts"]["measuredControlsKept"], json!(2));
        assert_eq!(diag["counts"]["measuredControlsOmitted"], json!(1));
        assert_eq!(diag["counts"]["mocksKept"], json!(8));
        assert_eq!(diag["counts"]["mocksOmitted"], json!(7));
        assert_eq!(diag["counts"]["generatedKept"], json!(10));
        assert_eq!(diag["counts"]["generatedOmitted"], json!(8));
        let omitted = diag["omitted"].as_array().expect("omitted list");
        assert_eq!(
            omitted.len(),
            5,
            "omitted list must respect max_omitted_diagnostics cap"
        );
        assert_eq!(diag["omittedUnlistedCount"], json!(3));
        assert_eq!(omitted[0]["category"], json!("measured-control"));
        assert_eq!(
            omitted[0]["reason"],
            json!("measured-control-budget-exceeded")
        );
        assert_eq!(omitted[1]["category"], json!("mock-legacy"));
        assert_eq!(omitted[1]["reason"], json!("mock-budget-exceeded"));
        for entry in omitted {
            let state_key = entry["state"].as_str().expect("omitted state key");
            assert!(
                !states.contains_key(state_key),
                "omitted state {state_key} must not also be emitted in states"
            );
        }

        // Repeat to confirm exact determinism of selection, omitted list, and JSON output.
        let mut again = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
        add_mock_states_with_limits(&mut again, &model, None, tight_limits);
        assert_eq!(inputs, again);
    }

    #[test]
    fn deterministic_ordering_places_declared_then_measured_then_mocks() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [{
                "id": "route:/",
                "name": "Home",
                "route": "/",
                "component": "src/app.tsx#Home",
                "origin": "syntax",
                "location": location.clone(),
            }],
            "components": [{
                "id": "src/app.tsx#Home",
                "name": "Home",
                "location": location.clone(),
                "slots": [
                    {
                        "id": "src/app.tsx#Home.alpha",
                        "name": "alpha",
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    },
                    {
                        "id": "src/app.tsx#Home.zetaWidth",
                        "name": "zetaWidth",
                        "kind": "external",
                        "type": {"kind":"enum","values":["wide","mobile"]},
                        "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                        "origin": "syntax",
                        "location": location.clone(),
                    },
                    {
                        "id": "src/app.tsx#Home.declaredSlot",
                        "name": "declaredSlot",
                        "kind": "local",
                        "type": {"kind":"string"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }
                ],
                "root": {"kind":"element","id":"src/app.tsx#Home@0","tag":"main","children":[],"location":location.clone()}
            }],
            "diagnostics": []
        }))
        .expect("model");

        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("dui.json"),
            json!({
                "sourceInputs": {
                    "defaultState": "review",
                    "states": {
                        "review": {"slots": {"src/app.tsx#Home.declaredSlot": "reviewed"}},
                        "empty": {"slots": {"src/app.tsx#Home.declaredSlot": ""}}
                    }
                }
            })
            .to_string(),
        )
        .expect("dui.json");

        let first = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        let second = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            first, second,
            "generation must be deterministic across runs"
        );

        let ordered = ordered_state_names(&first);
        let declared_end = ordered
            .iter()
            .position(|name| name.starts_with("mock:"))
            .expect("mock states start");
        assert_eq!(&ordered[..declared_end], &["review", "default", "empty"]);

        let measured_positions: Vec<usize> =
            ["mock:Home.zetaWidth-mobile", "mock:Home.zetaWidth-wide"]
                .iter()
                .map(|name| {
                    ordered
                        .iter()
                        .position(|entry| entry == name)
                        .unwrap_or_else(|| panic!("missing measured state {name}: {ordered:?}"))
                })
                .collect();
        let mock_positions: Vec<usize> = ["mock:Home.alpha-false", "mock:Home.alpha-true"]
            .iter()
            .map(|name| {
                ordered
                    .iter()
                    .position(|entry| entry == name)
                    .unwrap_or_else(|| panic!("missing mock state {name}: {ordered:?}"))
            })
            .collect();
        assert!(
            measured_positions.iter().all(|m| *m >= declared_end),
            "measured controls must follow declared states: {ordered:?}"
        );
        assert!(
            measured_positions
                .iter()
                .all(|m| mock_positions.iter().all(|k| m < k)),
            "measured controls must precede ordinary mocks even when ordinary mock names sort earlier: {ordered:?}"
        );

        let route_order =
            deterministic_state_names_for_route(Some(&first), &model, "src/app.tsx#Home");
        let route_measured = route_order
            .iter()
            .position(|name| name == "mock:Home.zetaWidth-wide")
            .expect("route measured control");
        let route_mock = route_order
            .iter()
            .position(|name| name == "mock:Home.alpha-false")
            .expect("route ordinary mock");
        assert_eq!(route_order[0], "review");
        assert!(
            route_measured < route_mock,
            "route state ordering must place measured controls before ordinary mocks: {route_order:?}"
        );
    }

    #[test]
    fn hard_mock_cap_strictly_bounds_state_count_and_size_on_large_models() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        // 120 components × 20 variants each = 2,400 mock variants -> strictly capped at HARD_MAX_MOCK_VARIANTS (1,536).
        let components = (0..120usize)
            .map(|comp_idx| {
                let comp_id = format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}");
                let slots = (0..10usize)
                    .map(|slot_idx| {
                        json!({
                            "id": format!("{comp_id}.flag{slot_idx}"),
                            "name": format!("flag{slot_idx}"),
                            "kind": "external",
                            "type": {"kind":"boolean"},
                            "origin": "syntax",
                            "location": location.clone(),
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "id": comp_id,
                    "name": format!("Comp{comp_idx:03}"),
                    "location": location.clone(),
                    "slots": slots,
                    "root": {
                        "kind": "element",
                        "id": format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}@0"),
                        "tag": "div",
                        "children": [],
                        "location": location.clone(),
                    }
                })
            })
            .collect::<Vec<_>>();
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [],
            "components": components,
            "diagnostics": []
        }))
        .expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        let diag = inputs["diagnostics"].as_object().expect("diagnostics");
        assert_eq!(diag["truncated"], json!(true));
        assert_eq!(diag["budget"]["mocks"], json!(HARD_MAX_MOCK_VARIANTS));
        assert_eq!(diag["counts"]["mocksKept"], json!(HARD_MAX_MOCK_VARIANTS));
        assert_eq!(
            diag["counts"]["mocksOmitted"],
            json!(2400 - HARD_MAX_MOCK_VARIANTS)
        );
        assert_eq!(
            diag["omitted"].as_array().expect("omitted").len(),
            MAX_OMITTED_DIAGNOSTIC_ENTRIES
        );
        assert_eq!(
            diag["omittedUnlistedCount"],
            json!((2400 - HARD_MAX_MOCK_VARIANTS) - MAX_OMITTED_DIAGNOSTIC_ENTRIES)
        );
        // Every single one of the 120 components retains fair coverage (at least 12 variants each).
        let states = inputs["states"].as_object().expect("states");
        for comp_idx in 0..120usize {
            let prefix = format!("mock:Comp{comp_idx:03}.");
            let count = states.keys().filter(|k| k.starts_with(&prefix)).count();
            assert!(
                count >= 12,
                "component Comp{comp_idx:03} should retain fair mock coverage, got {count}"
            );
        }
    }

    #[test]
    fn enriched_compiler_shapes_do_not_displace_existing_review_states() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let location = json!({"file":"src/noise.tsx","line":1,"column":1,"start":0,"end":8});
        let noise_ids = (0..12)
            .map(|index| format!("src/noise.tsx#Noise.enriched{index}"))
            .collect::<Vec<_>>();
        let noise_slots = noise_ids
            .iter()
            .enumerate()
            .map(|(index, id)| {
                json!({
                    "id":id,
                    "name":format!("enriched{index}"),
                    "kind":"external",
                    "type":{"kind":"unknown"},
                    "origin":"syntax",
                    "location":location.clone(),
                })
            })
            .collect::<Vec<_>>();
        raw["components"]
            .as_array_mut()
            .expect("components")
            .insert(
                0,
                json!({
                    "id":"src/noise.tsx#Noise",
                    "name":"Noise",
                    "location":location.clone(),
                    "slots":noise_slots,
                    "root":{
                        "kind":"element",
                        "id":"src/noise.tsx#Noise@0",
                        "tag":"main",
                        "children":[],
                        "location":location.clone(),
                    },
                }),
            );
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let bag_id = "src/routes/login.tsx#LoginPage.bag";
        assert!(
            type_queries(&model)
                .iter()
                .any(|query| query["id"] == json!(bag_id)),
            "the regression input is inside the legacy type-query budget"
        );

        let boolean_fields = (0..64)
                .map(|index| {
                    json!({"name":format!("field{index}"),"optional":false,"shape":{"kind":"boolean"}})
                })
                .collect::<Vec<_>>();
        let rich_object = json!({"kind":"object","fields":boolean_fields});
        let mut rows = noise_ids
            .iter()
            .map(|id| {
                json!({
                    "id":id,
                    "type":"RichNoise",
                    "shape":rich_object,
                    "evidence":"checked",
                    "targetIdentifier":false
                })
            })
            .collect::<Vec<_>>();
        rows.push(json!({
            "id":bag_id,
            "type":"Bag | null",
            "shape":{"kind":"union","members":[
                {"kind":"literal","value":null},
                {"kind":"object","fields":[
                    {"name":"busy","optional":false,"shape":{"kind":"boolean"}},
                    {"name":"step","optional":false,"shape":{"kind":"union","members":[
                        {"kind":"literal","value":"email"},
                        {"kind":"literal","value":"password"}
                    ]}}
                ]}
            ]},
            "evidence":"checked",
            "targetIdentifier":true
        }));
        let oracle = json!({"inputTypes":rows});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        assert_eq!(
            states["mock:LoginPage.bag-object"]["slots"][bag_id]["busy"],
            json!(false),
            "the pre-overlay Obora review state must survive richer compiler-only shapes"
        );
        let noise_states = states
            .keys()
            .filter(|name| name.starts_with("mock:Noise.enriched"))
            .count();
        assert!(
            noise_states < 12 * 65,
            "enriched-only variants are lower priority under the variant cap: {noise_states}"
        );
        let diag = inputs["diagnostics"]
            .as_object()
            .expect("truncating enriched variants must emit explicit diagnostics");
        assert_eq!(diag["truncated"], json!(true));
        assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
        assert_eq!(
            diag["counts"]["mocksOmitted"].as_u64(),
            Some((12 * 65 - noise_states) as u64)
        );
    }
}

//! The values a screen starts from: declared fields, slots and statically evaluated defaults.

use crate::assets::{input_assets, resolve_asset_map};
use crate::environment_layer::layer_environment;
use crate::expander::state::Expander;
use crate::options::{ExpandError, ExpandOptions, InputEnvironment, InputValues, error};
use crate::runtime::json::runtime_json;
use crate::runtime::style_input::runtime_style_css_key;
use crate::runtime::value::{RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn collect_expression_slot_refs(expression: &sm::Expr, out: &mut BTreeSet<String>) {
    match expression {
        sm::Expr::Slot { slot, .. } | sm::Expr::Item { list: slot, .. } => {
            out.insert(slot.clone());
        }
        _ => {}
    }
    if let Ok(value) = serde_json::to_value(expression) {
        collect_serialized_slot_refs(&value, out);
    }
}

fn collect_serialized_slot_refs(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("slot")
                && let Some(slot) = object.get("slot").and_then(Value::as_str)
            {
                out.insert(slot.to_owned());
            }
            for child in object.values() {
                collect_serialized_slot_refs(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_serialized_slot_refs(child, out);
            }
        }
        _ => {}
    }
}

pub(crate) fn static_scope(slots: &BTreeMap<String, RuntimeValue>) -> Scope {
    Scope {
        viewport: None,
        contexts: None,
        route_outlet: None,
        slots: slots.clone(),
        unproven_slots: BTreeMap::new(),
        items: BTreeMap::new(),
        bindings: BTreeMap::new(),
        class_slots: BTreeMap::new(),
        expressions: Rc::new(BTreeMap::new()),
        stack: Vec::new(),
        pure_depth: 0,
        pure_parameters: BTreeSet::new(),
        runtime_location: None,
    }
}

fn seed_static_slot(
    expander: &mut Expander,
    model: &sm::SourceModel,
    id: &str,
    slots: &mut BTreeMap<String, RuntimeValue>,
    visiting: &mut BTreeSet<String>,
    depth: usize,
) {
    if slots.contains_key(id) || depth > 4 || !visiting.insert(id.to_owned()) {
        return;
    }
    let Some(slot) = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter())
        .find(|slot| slot.id == id)
    else {
        visiting.remove(id);
        return;
    };
    if let Some(initial) = &slot.initial {
        let mut refs = BTreeSet::new();
        collect_expression_slot_refs(initial, &mut refs);
        for reference in refs {
            if reference != id {
                seed_static_slot(expander, model, &reference, slots, visiting, depth + 1);
            }
        }
        let mut budget = 65_536;
        let scope = static_scope(slots);
        let value = expander.eval_expr(initial, &scope, None, &mut budget);
        if value.known && !matches!(value.value, RuntimeValue::Unknown) {
            slots.insert(id.to_owned(), value.value);
        }
    }
    visiting.remove(id);
}

/// Evaluate one already-lowered, source-proven first-render expression against the JSON
/// static assets referenced by that expression. This helper is intentionally narrow: it
/// performs no I/O, creates no reviewer input, and returns `None` whenever any subvalue is
/// unresolved. It exists so archive preparation can settle bounded pure application data
/// using the same evaluator and limits as expansion rather than duplicating the semantics.
pub fn evaluate_static_expression(
    model: &sm::SourceModel,
    expression: &sm::Expr,
    assets: BTreeMap<String, Value>,
) -> Option<Value> {
    let values = InputValues {
        assets,
        ..InputValues::default()
    };
    let options = ExpandOptions {
        component: "static-expression".to_owned(),
        values,
        viewport: None,
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    let mut expander = Expander::new(model, &options);
    let mut budget = 262_144;
    let mut slots = BTreeMap::new();
    // First-visit proofs may read first-render state (for example the condition that
    // mounts a child). Seed only the transitive slot reads of this expression, depth
    // bounded; a cycle or an opaque initializer simply stays absent.
    let mut refs = BTreeSet::new();
    collect_expression_slot_refs(expression, &mut refs);
    let mut visiting = BTreeSet::new();
    for slot in refs {
        seed_static_slot(&mut expander, model, &slot, &mut slots, &mut visiting, 0);
    }
    let scope = Scope {
        viewport: None,
        contexts: None,
        route_outlet: None,
        slots,
        unproven_slots: BTreeMap::new(),
        items: BTreeMap::new(),
        bindings: BTreeMap::new(),
        class_slots: BTreeMap::new(),
        expressions: Rc::new(BTreeMap::new()),
        stack: Vec::new(),
        pure_depth: 0,
        pure_parameters: BTreeSet::new(),
        runtime_location: None,
    };
    let value = expander.eval_expr(expression, &scope, None, &mut budget);
    value.known.then(|| runtime_json(&value.value))?
}

/// Read one state from the normalized `sourceInputs` shape used by `dui.json`.
/// The reserved `default` state is the first-visit layer: it is applied underneath the
/// declared default state and is also the expansion state when no project default exists.
/// Other named states remain exact, except additive `mock:` states, which layer over the
/// same default base so they cannot drop structure visible in the default expansion.
/// Without a state name the declared default is used;
/// without a default the first sorted state is used, keeping the operation deterministic.
pub fn input_values(
    source_inputs: &Value,
    state: Option<&str>,
) -> Result<InputValues, ExpandError> {
    let root = source_inputs
        .as_object()
        .ok_or_else(|| error("sourceInputs must be an object"))?;
    let states = root
        .get("states")
        .and_then(Value::as_object)
        .ok_or_else(|| error("sourceInputs.states must be an object"))?;
    if states.is_empty() {
        return Err(error("sourceInputs.states must not be empty"));
    }
    let declared_default = root.get("defaultState").and_then(Value::as_str);
    let selected = match state {
        Some("default") => declared_default.unwrap_or("default").to_owned(),
        Some(state) => state.to_owned(),
        None => declared_default
            .map(str::to_owned)
            .or_else(|| states.keys().next().cloned())
            .ok_or_else(|| error("sourceInputs has no selectable state"))?,
    };
    let entry = states
        .get(&selected)
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("sourceInputs state {selected:?} does not exist")))?;
    let default_layer = states.get("default").and_then(Value::as_object);
    let use_default_layer =
        declared_default == Some(selected.as_str()) || selected.starts_with("mock:");
    let read = |entry: &Map<String, Value>,
                name: &str,
                out: &mut BTreeMap<String, Value>|
     -> Result<(), ExpandError> {
        if let Some(raw) = entry.get(name) {
            let object = raw.as_object().ok_or_else(|| {
                error(format!(
                    "sourceInputs state {selected:?}.{name} must be an object"
                ))
            })?;
            for (key, value) in object {
                out.insert(key.clone(), value.clone());
            }
        }
        Ok(())
    };
    let read_provenance = |entry: &Map<String, Value>,
                           name: &str,
                           out: &mut BTreeMap<String, String>|
     -> Result<(), ExpandError> {
        if let Some(raw) = entry
            .get("provenance")
            .and_then(Value::as_object)
            .and_then(|p| p.get(name))
        {
            let object = raw.as_object().ok_or_else(|| {
                error(format!(
                    "sourceInputs state {selected:?}.provenance.{name} must be an object"
                ))
            })?;
            for (key, value) in object {
                if let Some(value) = value.as_str() {
                    out.insert(key.clone(), value.to_owned());
                }
            }
        }
        Ok(())
    };
    let mut slots = BTreeMap::new();
    let mut expressions = BTreeMap::new();
    let mut slot_provenance = BTreeMap::new();
    let mut expression_provenance = BTreeMap::new();
    let mut environment = InputEnvironment::default();
    let mock_state = selected.starts_with("mock:");
    let layer = |entry: &Map<String, Value>,
                 slots: &mut BTreeMap<String, Value>,
                 expressions: &mut BTreeMap<String, Value>,
                 slot_provenance: &mut BTreeMap<String, String>,
                 expression_provenance: &mut BTreeMap<String, String>,
                 environment: &mut InputEnvironment|
     -> Result<(), ExpandError> {
        layer_environment(entry, &selected, environment)?;
        crate::text_selection::layer(entry, &selected, &mut environment.text_selection)?;
        read(entry, "slots", slots)?;
        read(entry, "expressions", expressions)?;
        read_provenance(entry, "slots", slot_provenance)?;
        read_provenance(entry, "expressions", expression_provenance)?;
        // A higher layer without explicit provenance still wins. Do not leave a lower
        // layer's mock label attached to a declared or first-visit-proven value.
        for (name, values, provenance) in [
            ("slots", slots as &BTreeMap<String, Value>, slot_provenance),
            (
                "expressions",
                expressions as &BTreeMap<String, Value>,
                expression_provenance,
            ),
        ] {
            let entry_values = entry.get(name).and_then(Value::as_object);
            let entry_provenance = entry
                .get("provenance")
                .and_then(Value::as_object)
                .and_then(|p| p.get(name))
                .and_then(Value::as_object);
            if let Some(entry_values) = entry_values {
                for key in entry_values.keys() {
                    if !entry_provenance.is_some_and(|p| p.contains_key(key))
                        && values.contains_key(key)
                    {
                        provenance.remove(key);
                    }
                }
            }
        }
        Ok(())
    };
    if mock_state {
        // Mock is the lowest layer. It fills runtime inputs that neither the first-visit
        // contract nor the declared project default proves, so mock expansion cannot drop
        // structure shown by those authoritative layers.
        layer(
            entry,
            &mut slots,
            &mut expressions,
            &mut slot_provenance,
            &mut expression_provenance,
            &mut environment,
        )?;
        if use_default_layer && let Some(layer_entry) = default_layer {
            let measured = entry
                .get("slots")
                .and_then(Value::as_object)
                .map(|values| {
                    values
                        .keys()
                        .filter(|key| {
                            entry
                                .get("provenance")
                                .and_then(Value::as_object)
                                .and_then(|p| p.get("slots"))
                                .and_then(Value::as_object)
                                .and_then(|p| p.get(*key))
                                .and_then(Value::as_str)
                                .is_some_and(|text| text.starts_with("measured:"))
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            layer(
                layer_entry,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
            // An explicitly selected measured domain is a control choice, not an estimate.
            // It must be able to replace the generated first-render value so reviewers can
            // inspect every finite runtime-measurement state; a project-declared default
            // still wins in the layer below.
            for key in measured {
                if let Some(value) = entry
                    .get("slots")
                    .and_then(Value::as_object)
                    .and_then(|values| values.get(&key))
                {
                    slots.insert(key.clone(), value.clone());
                }
                if let Some(value) = entry
                    .get("provenance")
                    .and_then(Value::as_object)
                    .and_then(|p| p.get("slots"))
                    .and_then(Value::as_object)
                    .and_then(|p| p.get(&key))
                    .and_then(Value::as_str)
                {
                    slot_provenance.insert(key, value.to_owned());
                }
            }
        }
        if declared_default.is_some_and(|name| name != selected && name != "default")
            && let Some(base) = declared_default
                .and_then(|name| states.get(name))
                .and_then(Value::as_object)
        {
            layer(
                base,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
        }
    } else {
        if use_default_layer && let Some(layer_entry) = default_layer {
            layer(
                layer_entry,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
        }
        layer(
            entry,
            &mut slots,
            &mut expressions,
            &mut slot_provenance,
            &mut expression_provenance,
            &mut environment,
        )?;
    }
    let assets = input_assets(root)?;
    let (slots, exact_slots) = resolve_asset_map(slots, &assets)?;
    let (expressions, exact_expressions) = resolve_asset_map(expressions, &assets)?;
    Ok(InputValues {
        slots,
        expressions,
        slot_provenance,
        expression_provenance,
        state: Some(selected),
        assets,
        environment,
        exact_slots,
        exact_expressions,
    })
}

/// The fields of a style object, which are kept sorted by name. `true` when they are in
/// declaration order instead: from the style text of an executed element, or from the source
/// positions of an object literal.
pub(crate) fn declared_fields<'a>(
    object: &'a RuntimeObject,
    inline_css: Option<&str>,
    style: &[sm::StyleDeclaration],
    unresolved: &[sm::UnresolvedStyle],
) -> (Vec<(&'a String, &'a RuntimeValue)>, bool) {
    let mut fields: Vec<_> = object.fields.iter().collect();
    let mut order = BTreeMap::<String, u32>::new();
    if let Some(css) = inline_css {
        for (index, piece) in dui_css::split_declarations(css).iter().enumerate() {
            if let Some((name, _)) = piece.split_once(':')
                && let Some(name) = dui_css::supports::declaration_property_name(name.trim())
            {
                order.insert(name, index as u32);
            }
        }
    } else {
        let records = style
            .iter()
            .filter(|item| item.from.syntax == sm::StyleSyntax::Inline)
            .map(|item| (item.from.text.as_str(), &item.from.location))
            .chain(
                unresolved
                    .iter()
                    .filter(|item| item.syntax == sm::StyleSyntax::Inline)
                    .map(|item| (item.text.as_str(), &item.location)),
            );
        let mut file: Option<&str> = None;
        for (text, location) in records {
            // A spread puts keys between the written ones.
            let Some((name, _)) = text.split_once(':').filter(|_| !text.starts_with("...")) else {
                return (fields, false);
            };
            let name = name.trim().trim_matches(['"', '\'']);
            if file.is_some_and(|file| file != location.file)
                || order
                    .insert(runtime_style_css_key(name), location.start)
                    .is_some_and(|start| start != location.start)
            {
                return (fields, false);
            }
            file = Some(&location.file);
        }
    }
    let position = |key: &str| order.get(&runtime_style_css_key(key)).copied();
    if !object.closed || fields.iter().any(|(key, _)| position(key).is_none()) {
        return (fields, false);
    }
    fields.sort_by_key(|(key, _)| position(key));
    (fields, true)
}

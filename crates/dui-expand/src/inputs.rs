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

/// The slots or the expressions of the applied layers, and where each value comes from.
struct LayeredValues {
    name: &'static str,
    values: BTreeMap<String, Value>,
    provenance: BTreeMap<String, String>,
}

type StateEntry = Map<String, Value>;

fn entry_provenance<'e>(entry: &'e StateEntry, name: &str) -> Option<&'e Value> {
    entry.get("provenance")?.as_object()?.get(name)
}

impl LayeredValues {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            values: BTreeMap::new(),
            provenance: BTreeMap::new(),
        }
    }

    fn read_values(&mut self, entry: &StateEntry, state: &str) -> Result<(), ExpandError> {
        let Some(raw) = entry.get(self.name) else {
            return Ok(());
        };
        let object = raw.as_object().ok_or_else(|| {
            let name = self.name;
            error(format!(
                "sourceInputs state {state:?}.{name} must be an object"
            ))
        })?;
        for (key, value) in object {
            self.values.insert(key.clone(), value.clone());
        }
        Ok(())
    }

    fn read_provenance(&mut self, entry: &StateEntry, state: &str) -> Result<(), ExpandError> {
        let Some(raw) = entry_provenance(entry, self.name) else {
            return Ok(());
        };
        let object = raw.as_object().ok_or_else(|| {
            let name = self.name;
            error(format!(
                "sourceInputs state {state:?}.provenance.{name} must be an object"
            ))
        })?;
        for (key, value) in object {
            if let Some(value) = value.as_str() {
                self.provenance.insert(key.clone(), value.to_owned());
            }
        }
        Ok(())
    }

    /// A higher layer without explicit provenance still wins. Do not leave a lower
    /// layer's mock label attached to a declared or first-visit-proven value.
    fn drop_replaced_provenance(&mut self, entry: &StateEntry) {
        let Some(values) = entry.get(self.name).and_then(Value::as_object) else {
            return;
        };
        let labelled = entry_provenance(entry, self.name).and_then(Value::as_object);
        for key in values.keys() {
            if !labelled.is_some_and(|labelled| labelled.contains_key(key)) {
                self.provenance.remove(key);
            }
        }
    }
}

/// What the layers of one state give, the later layer over the earlier one.
struct InputLayers<'s> {
    state: &'s str,
    slots: LayeredValues,
    expressions: LayeredValues,
    environment: InputEnvironment,
}

impl<'s> InputLayers<'s> {
    fn new(state: &'s str) -> Self {
        Self {
            state,
            slots: LayeredValues::new("slots"),
            expressions: LayeredValues::new("expressions"),
            environment: InputEnvironment::default(),
        }
    }

    fn apply(&mut self, entry: &StateEntry) -> Result<(), ExpandError> {
        layer_environment(entry, self.state, &mut self.environment)?;
        crate::text_selection::layer(entry, self.state, &mut self.environment.text_selection)?;
        self.slots.read_values(entry, self.state)?;
        self.expressions.read_values(entry, self.state)?;
        self.slots.read_provenance(entry, self.state)?;
        self.expressions.read_provenance(entry, self.state)?;
        self.slots.drop_replaced_provenance(entry);
        self.expressions.drop_replaced_provenance(entry);
        Ok(())
    }

    /// An explicitly selected measured domain is a control choice, not an estimate.
    /// It must be able to replace the generated first-render value so reviewers can
    /// inspect every finite runtime-measurement state; a project-declared default
    /// still wins in the layer above.
    fn apply_measured_slots(&mut self, entry: &StateEntry) {
        let Some(values) = entry.get("slots").and_then(Value::as_object) else {
            return;
        };
        let provenance = entry_provenance(entry, "slots").and_then(Value::as_object);
        for (key, value) in values {
            let measured = provenance
                .and_then(|provenance| provenance.get(key)?.as_str())
                .filter(|text| text.starts_with("measured:"));
            if let Some(measured) = measured {
                self.slots.values.insert(key.clone(), value.clone());
                self.slots
                    .provenance
                    .insert(key.clone(), measured.to_owned());
            }
        }
    }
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
    let entry_of = |name: &str| states.get(name).and_then(Value::as_object);
    let entry = entry_of(&selected)
        .ok_or_else(|| error(format!("sourceInputs state {selected:?} does not exist")))?;
    let first_visit = entry_of("default");
    let mut layers = InputLayers::new(&selected);
    if selected.starts_with("mock:") {
        // Mock is the lowest layer. It fills runtime inputs that neither the first-visit
        // contract nor the declared project default proves, so mock expansion cannot drop
        // structure shown by those authoritative layers.
        layers.apply(entry)?;
        if let Some(first_visit) = first_visit {
            layers.apply(first_visit)?;
            layers.apply_measured_slots(entry);
        }
        if let Some(base) = declared_default
            .filter(|name| *name != selected && *name != "default")
            .and_then(entry_of)
        {
            layers.apply(base)?;
        }
    } else {
        if declared_default == Some(selected.as_str())
            && let Some(first_visit) = first_visit
        {
            layers.apply(first_visit)?;
        }
        layers.apply(entry)?;
    }
    let InputLayers {
        slots,
        expressions,
        environment,
        ..
    } = layers;
    let assets = input_assets(root)?;
    let (slot_values, exact_slots) = resolve_asset_map(slots.values, &assets)?;
    let (expression_values, exact_expressions) = resolve_asset_map(expressions.values, &assets)?;
    Ok(InputValues {
        slots: slot_values,
        expressions: expression_values,
        slot_provenance: slots.provenance,
        expression_provenance: expressions.provenance,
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

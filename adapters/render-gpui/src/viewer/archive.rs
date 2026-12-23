use super::evidence::{CommentList, DiffReport};
use super::value_sets::{ListCount, SavedValueSet, slugify};
use crate::{
    RenderEnv, RenderReport, SharedLayout, SharedPaintContext, analyze_model, canvas_background,
    layout_shared, render_env_for_model,
};
use dui_core::source_model::{
    EdgeKind, EdgeTarget, Expr, ItemSchema, Match, Node, Slot, SourceModel, TypeRef,
};
use gpui::Window;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// One reviewer-supplied or mock state entry from `source-inputs.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceInputState {
    pub slots: BTreeMap<String, Value>,
    pub expressions: BTreeMap<String, Value>,
    pub slot_provenance: BTreeMap<String, String>,
    pub expression_provenance: BTreeMap<String, String>,
}

/// One omitted generated state variant recorded in `source-inputs.json` diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OmittedVariant {
    pub state: String,
    pub slot: String,
    pub component: String,
    pub category: String,
    pub reason: String,
}

/// Truncation diagnostics from `source-inputs.json` when the generated state budget was exceeded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceInputTruncation {
    pub message: String,
    pub kept_count: usize,
    pub omitted_count: usize,
    pub omitted_unlisted_count: usize,
    pub omitted: Vec<OmittedVariant>,
}

/// Decoded `source-inputs.json` archive file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceInputs {
    pub default_state: Option<String>,
    pub states: BTreeMap<String, SourceInputState>,
    pub truncation: Option<SourceInputTruncation>,
}

impl SourceInputs {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(raw: &Value) -> Result<Self, String> {
        let raw_states = raw
            .get("states")
            .and_then(Value::as_object)
            .ok_or("Invalid source-inputs: missing states object")?;
        let mut states = BTreeMap::new();
        for (name, entry) in raw_states {
            let Some(obj) = entry.as_object() else {
                return Err(format!("Invalid source-inputs state '{name}'"));
            };
            let mut state = SourceInputState::default();
            if let Some(slots) = obj.get("slots").and_then(Value::as_object) {
                for (k, v) in slots {
                    state.slots.insert(k.clone(), v.clone());
                }
            }
            if let Some(exprs) = obj.get("expressions").and_then(Value::as_object) {
                for (k, v) in exprs {
                    state.expressions.insert(k.clone(), v.clone());
                }
            }
            if let Some(prov) = obj.get("provenance").and_then(Value::as_object) {
                if let Some(slots) = prov.get("slots").and_then(Value::as_object) {
                    for (k, v) in slots {
                        if let Some(s) = v.as_str() {
                            state.slot_provenance.insert(k.clone(), s.to_owned());
                        }
                    }
                }
                if let Some(exprs) = prov.get("expressions").and_then(Value::as_object) {
                    for (k, v) in exprs {
                        if let Some(s) = v.as_str() {
                            state.expression_provenance.insert(k.clone(), s.to_owned());
                        }
                    }
                }
            }
            states.insert(name.clone(), state);
        }
        let default_state = raw
            .get("defaultState")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(default) = &default_state
            && !states.contains_key(default)
        {
            return Err(format!("Invalid defaultState '{default}'"));
        }
        let truncation = raw
            .get("diagnostics")
            .and_then(Value::as_object)
            .filter(|diag| diag.get("truncated").and_then(Value::as_bool) == Some(true))
            .and_then(|diag| {
                let omitted = diag
                    .get("omitted")
                    .and_then(Value::as_array)
                    .map(|entries| {
                        entries
                            .iter()
                            .filter_map(|entry| {
                                let obj = entry.as_object()?;
                                Some(OmittedVariant {
                                    state: obj.get("state")?.as_str()?.to_owned(),
                                    slot: obj
                                        .get("slot")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    component: obj
                                        .get("component")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    category: obj
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    reason: obj
                                        .get("reason")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let counts = diag.get("counts").and_then(Value::as_object);
                let omitted_count = counts
                    .and_then(|c| c.get("generatedOmitted"))
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(omitted.len());
                let kept_count = counts
                    .and_then(|c| c.get("generatedKept"))
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                let omitted_unlisted_count = diag
                    .get("omittedUnlistedCount")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                if omitted_count == 0 && omitted.is_empty() {
                    return None;
                }
                let message = diag
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Generated state budget truncated")
                    .to_owned();
                Some(SourceInputTruncation {
                    message,
                    kept_count,
                    omitted_count,
                    omitted_unlisted_count,
                    omitted,
                })
            });
        Ok(Self {
            default_state,
            states,
            truncation,
        })
    }

    fn resolve_slots(&self, state_name: &str) -> BTreeMap<String, Value> {
        let Some(selected) = self.states.get(state_name) else {
            return BTreeMap::new();
        };
        let is_mock = state_name.starts_with("mock:");
        let mut out = BTreeMap::new();
        if (self.default_state.as_deref() == Some(state_name) || is_mock)
            && let Some(base) = self.states.get("default")
        {
            for (k, v) in &base.slots {
                out.insert(k.clone(), v.clone());
            }
        }
        if is_mock
            && let Some(default_name) = self.default_state.as_deref()
            && default_name != "default"
            && let Some(declared_default) = self.states.get(default_name)
        {
            for (k, v) in &declared_default.slots {
                out.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in &selected.slots {
            out.insert(k.clone(), v.clone());
        }
        out
    }
}

/// One declared named state for a screen, sourced from `source-inputs.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredState {
    pub id: String,
    pub label: String,
    pub is_measured: bool,
    pub is_mock: bool,
    pub slots: BTreeMap<String, Value>,
    pub provenance: Vec<String>,
}

/// One declared overlay/dialog component reachable from a screen via a `present` edge or `#overlay:` route.
#[derive(Clone)]
pub struct DeclaredOverlay {
    pub id: String,
    pub name: String,
    pub route: String,
    component: Rc<Value>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChoiceKind {
    Boolean,
    Enum,
    SlotPresence,
}

impl ChoiceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::SlotPresence => "slot",
        }
    }
}

#[derive(Clone)]
pub struct Choice {
    pub name: String,
    pub id: String,
    pub kind: ChoiceKind,
    values: Vec<Value>,
    pub current: Option<Value>,
}

impl Choice {
    fn new(slot: &Slot, branch_values: &[Value], outlet_slots: &BTreeSet<String>) -> Option<Self> {
        let mut current = if let Some(Expr::Literal { value }) = &slot.initial {
            Some(value.clone())
        } else {
            None
        };
        let (kind, values) = match &slot.ty {
            TypeRef::Boolean => (ChoiceKind::Boolean, vec![json!(false), json!(true)]),
            TypeRef::Enum { values } if !values.is_empty() => (ChoiceKind::Enum, values.clone()),
            TypeRef::Node => {
                current = Some(json!("present"));
                (
                    ChoiceKind::SlotPresence,
                    vec![json!("present"), json!("empty")],
                )
            }
            _ if outlet_slots.contains(&slot.id) => {
                current = Some(json!("present"));
                (
                    ChoiceKind::SlotPresence,
                    vec![json!("present"), json!("empty")],
                )
            }
            TypeRef::String | TypeRef::Number | TypeRef::Unknown { .. }
                if !branch_values.is_empty() =>
            {
                let mut collected = Vec::new();
                if let Some(init) = &current
                    && is_scalar(init)
                {
                    collected.push(init.clone());
                }
                for val in branch_values {
                    if is_scalar(val) && !collected.contains(val) {
                        collected.push(val.clone());
                    }
                }
                if collected.len() < 2 {
                    return None;
                }
                (ChoiceKind::Enum, collected)
            }
            TypeRef::Enum { .. }
            | TypeRef::String
            | TypeRef::Number
            | TypeRef::Array { .. }
            | TypeRef::Object { .. }
            | TypeRef::Function
            | TypeRef::Unknown { .. } => return None,
        };
        Some(Self {
            name: slot.name.clone(),
            id: slot.id.clone(),
            kind,
            values,
            current,
        })
    }

    pub fn values(&self) -> &[Value] {
        &self.values
    }

    pub fn cycle(&mut self) {
        let next = self
            .values
            .iter()
            .position(|v| Some(v) == self.current.as_ref())
            .map_or(0, |i| (i + 1) % self.values.len());
        self.current = Some(self.values[next].clone());
    }

    pub fn set_index(&mut self, index: usize) {
        if let Some(value) = self.values.get(index) {
            self.current = Some(value.clone());
        }
    }

    pub fn set_if_valid(&mut self, value: &Value) {
        if self.values.contains(value) {
            self.current = Some(value.clone());
        }
    }

    pub fn set_str(&mut self, raw: &str) -> bool {
        let trimmed = raw.trim();
        let target = match self.kind {
            ChoiceKind::Boolean => match trimmed.to_ascii_lowercase().as_str() {
                "true" | "1" | "on" => Some(Value::Bool(true)),
                "false" | "0" | "off" => Some(Value::Bool(false)),
                _ => None,
            },
            ChoiceKind::SlotPresence => match trimmed.to_ascii_lowercase().as_str() {
                "present" | "true" | "filled" => Some(json!("present")),
                "empty" | "false" | "none" | "null" => Some(json!("empty")),
                _ => None,
            },
            ChoiceKind::Enum => self
                .values
                .iter()
                .find(|v| Self::display_value(v) == trimmed)
                .cloned(),
        };
        if let Some(val) = target
            && self.values.contains(&val)
        {
            self.current = Some(val);
            true
        } else {
            false
        }
    }

    pub fn display_value(value: &Value) -> String {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    }
}

/// Interactive list-count control discovered from a `Node::List` on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ListControl {
    pub id: String,
    pub name: String,
    pub source_slot: Option<String>,
    pub item_name: String,
    pub item_type: TypeRef,
    pub schema_known: bool,
    pub count: ListCount,
    pub user_override: bool,
    initial_items: Option<Vec<Value>>,
}

impl ListControl {
    fn source_items<'a>(&'a self, state: Option<&'a DeclaredState>) -> Option<&'a Vec<Value>> {
        state
            .and_then(|s| s.slots.get(self.source_slot.as_ref()?))
            .and_then(Value::as_array)
            .or(self.initial_items.as_ref())
    }

    fn restore_source(&mut self, state: Option<&DeclaredState>) {
        self.count = ListCount::from_len(self.source_items(state).map_or(1, Vec::len));
        self.user_override = false;
    }

    pub fn item_count(&self, state: Option<&DeclaredState>) -> usize {
        if !self.user_override
            && let Some(items) = self.source_items(state)
        {
            return items.len();
        }
        self.count.count()
    }

    pub fn set_count(&mut self, count: ListCount) {
        self.count = count;
        self.user_override = true;
    }
}

fn is_scalar(value: &Value) -> bool {
    value.is_string() || value.is_number() || value.is_boolean()
}

fn is_type_known(ty: &TypeRef, schemas: &BTreeMap<String, ItemSchema>, depth: usize) -> bool {
    if depth > 6 {
        return false;
    }
    match ty {
        TypeRef::Boolean | TypeRef::String | TypeRef::Number => true,
        TypeRef::Enum { values } => !values.is_empty(),
        TypeRef::Array { item } => is_type_known(item, schemas, depth + 1),
        TypeRef::Object { schema } => schemas.contains_key(schema),
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => false,
    }
}

/// Deterministically synthesize one mock item value strictly from declared `TypeRef`
/// and `ItemSchema` facts. Unknown, node, function, or missing-schema types return
/// `None` so they stay explicit placeholders and are never invented.
pub(crate) fn generate_mock_value(
    ty: &TypeRef,
    schemas: &BTreeMap<String, ItemSchema>,
    field_name: &str,
    item_index: usize,
    depth: usize,
) -> Option<Value> {
    if depth > 6 {
        return None;
    }
    match ty {
        TypeRef::Boolean => Some(Value::Bool(item_index % 2 == 1)),
        TypeRef::Number => Some(json!(item_index)),
        TypeRef::String => Some(json!(format!("mock {field_name} {item_index}"))),
        TypeRef::Enum { values } => {
            (!values.is_empty()).then(|| values[(item_index - 1) % values.len()].clone())
        }
        TypeRef::Array { item } => Some(
            generate_mock_value(item, schemas, field_name, item_index, depth + 1)
                .map_or_else(|| json!([]), |entry| json!([entry])),
        ),
        TypeRef::Object { schema } => {
            let item_schema = schemas.get(schema)?;
            let mut map = Map::new();
            for field in &item_schema.fields {
                if let Some(val) =
                    generate_mock_value(&field.ty, schemas, &field.name, item_index, depth + 1)
                {
                    map.insert(field.name.clone(), val);
                }
            }
            Some(Value::Object(map))
        }
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => None,
    }
}

fn collect_node_facts(
    node: &Node,
    slots: &[Slot],
    schemas: &BTreeMap<String, ItemSchema>,
    branch_vals: &mut BTreeMap<String, Vec<Value>>,
    outlet_slots: &mut BTreeSet<String>,
    lists: &mut Vec<ListControl>,
) {
    match node {
        Node::Branch(branch) => {
            if let Expr::Slot { slot, path } = &branch.on
                && path.is_empty()
            {
                let entry = branch_vals.entry(slot.clone()).or_default();
                for arm in &branch.arms {
                    match &arm.when {
                        Match::Equals(v) => {
                            if is_scalar(v) && !entry.contains(v) {
                                entry.push(v.clone());
                            }
                        }
                        Match::Truthy(_) | Match::Otherwise => {}
                    }
                }
            }
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
                }
            }
        }
        Node::Outlet(outlet) => {
            outlet_slots.insert(outlet.slot.clone());
        }
        Node::List(list) => {
            if !lists.iter().any(|existing| existing.id == list.id) {
                let source_slot = match &list.source {
                    Expr::Slot { slot, path } if path.is_empty() => Some(slot.clone()),
                    _ => None,
                };
                let slot_decl = source_slot
                    .as_deref()
                    .and_then(|id| slots.iter().find(|s| s.id == id));
                let name = slot_decl
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| list.item.clone());
                let item_type = if !matches!(list.item_type, TypeRef::Unknown { .. }) {
                    list.item_type.clone()
                } else if let Some(TypeRef::Array { item }) = slot_decl.map(|s| &s.ty) {
                    (**item).clone()
                } else {
                    list.item_type.clone()
                };
                let initial_items = match &list.source {
                    Expr::Literal {
                        value: Value::Array(items),
                    } => Some(items.clone()),
                    _ => match slot_decl.and_then(|s| s.initial.as_ref()) {
                        Some(Expr::Literal {
                            value: Value::Array(items),
                        }) => Some(items.clone()),
                        _ => None,
                    },
                };
                let initial_count = ListCount::from_len(initial_items.as_ref().map_or(1, Vec::len));
                let schema_known = is_type_known(&item_type, schemas, 0);
                lists.push(ListControl {
                    id: list.id.clone(),
                    name,
                    source_slot,
                    item_name: list.item.clone(),
                    item_type,
                    schema_known,
                    count: initial_count,
                    initial_items,
                    user_override: false,
                });
            }
            for child in &list.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Element(el) => {
            for child in &el.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Fragment(frag) => {
            for child in &frag.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Instance(inst) => {
            for child in &inst.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::CreateElement(create) => {
            for child in &create.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::RenderFunction(rf) => {
            for child in &rf.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Text(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}

struct ProjectionContext<'a> {
    bindings: &'a BTreeMap<String, Value>,
    slot_presence: &'a BTreeMap<String, bool>,
    slot_names: &'a BTreeMap<String, String>,
    list_items: &'a BTreeMap<String, Vec<Option<Value>>>,
    item_env: BTreeMap<String, Option<Value>>,
}

#[derive(Clone, Debug)]
enum EvalOutcome {
    Value(Value),
    Presence(bool),
}

impl EvalOutcome {
    fn into_branch_value(self) -> Value {
        match self {
            Self::Value(v) => v,
            Self::Presence(present) => Value::Bool(present),
        }
    }

    fn into_scalar(self) -> Option<Value> {
        match self {
            Self::Value(v) if is_scalar(&v) => Some(v),
            Self::Value(_) | Self::Presence(_) => None,
        }
    }
}

fn traverse_path(root: &Value, path: &[String]) -> Option<Value> {
    let mut current = root;
    for (idx, segment) in path.iter().enumerate() {
        let is_last = idx + 1 == path.len();
        match current {
            Value::Object(map) => {
                current = map.get(segment)?;
            }
            Value::Array(arr) if segment == "length" && is_last => {
                return Some(json!(arr.len()));
            }
            Value::String(s) if segment == "length" && is_last => {
                return Some(json!(s.chars().count()));
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_) => {
                return None;
            }
        }
    }
    Some(current.clone())
}

fn json_values_equal(left: &Value, right: &Value) -> bool {
    if let (Some(a), Some(b)) = (left.as_f64(), right.as_f64()) {
        return a == b;
    }
    left == right
}

fn expr_path(expr: &Value) -> Vec<String> {
    expr.get("path")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn eval_expr(expr: &Value, ctx: &ProjectionContext<'_>) -> Option<EvalOutcome> {
    match expr.get("kind").and_then(Value::as_str)? {
        "literal" => expr.get("value").cloned().map(EvalOutcome::Value),
        "slot" => {
            let slot_id = expr.get("slot")?.as_str()?;
            let path = expr_path(expr);
            if let Some(root) = ctx.bindings.get(slot_id) {
                return traverse_path(root, &path).map(EvalOutcome::Value);
            }
            if path.is_empty()
                && let Some(&present) = ctx.slot_presence.get(slot_id)
            {
                return Some(EvalOutcome::Presence(present));
            }
            None
        }
        "item" => {
            let list_id = expr.get("list")?.as_str()?;
            let path = expr_path(expr);
            let root = ctx.item_env.get(list_id)?.as_ref()?;
            traverse_path(root, &path).map(EvalOutcome::Value)
        }
        "unary" => {
            let val = eval_expr(expr.get("value")?, ctx)?.into_branch_value();
            match expr.get("operator").and_then(Value::as_str)? {
                "!" => Some(EvalOutcome::Value(Value::Bool(!value_truthy(&val)))),
                _ => None,
            }
        }
        "binary" => {
            let op = expr.get("operator").and_then(Value::as_str)?;
            if op == "&&" {
                let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
                if !value_truthy(&left) {
                    return Some(EvalOutcome::Value(left));
                }
                return eval_expr(expr.get("right")?, ctx);
            }
            if op == "||" {
                let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
                if value_truthy(&left) {
                    return Some(EvalOutcome::Value(left));
                }
                return eval_expr(expr.get("right")?, ctx);
            }
            let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
            let right = eval_expr(expr.get("right")?, ctx)?.into_branch_value();
            let result = match op {
                "===" | "==" => Value::Bool(json_values_equal(&left, &right)),
                "!==" | "!=" => Value::Bool(!json_values_equal(&left, &right)),
                ">" => Value::Bool(left.as_f64()? > right.as_f64()?),
                ">=" => Value::Bool(left.as_f64()? >= right.as_f64()?),
                "<" => Value::Bool(left.as_f64()? < right.as_f64()?),
                "<=" => Value::Bool(left.as_f64()? <= right.as_f64()?),
                _ => return None,
            };
            Some(EvalOutcome::Value(result))
        }
        "conditional" => {
            let cond = eval_expr(expr.get("condition")?, ctx)?.into_branch_value();
            if value_truthy(&cond) {
                eval_expr(expr.get("consequent")?, ctx)
            } else {
                eval_expr(expr.get("alternate")?, ctx)
            }
        }
        _ => None,
    }
}

fn expr_subject(expr: &Value, ctx: &ProjectionContext<'_>) -> String {
    match expr.get("kind").and_then(Value::as_str) {
        Some("slot") => {
            let slot_id = expr.get("slot").and_then(Value::as_str).unwrap_or("slot");
            let base = ctx
                .slot_names
                .get(slot_id)
                .map(String::as_str)
                .unwrap_or(slot_id);
            let path = expr_path(expr);
            if path.is_empty() {
                base.to_owned()
            } else {
                format!("{base}.{}", path.join("."))
            }
        }
        Some("item") => {
            let path = expr_path(expr);
            if path.is_empty() {
                "item".to_owned()
            } else {
                format!("item.{}", path.join("."))
            }
        }
        Some("opaque") => expr
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("opaque")
            .to_owned(),
        _ => "unproven".to_owned(),
    }
}

fn value_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn arm_matches(when: &Value, value: &Value) -> bool {
    if when.as_str() == Some("otherwise") {
        return true;
    }
    if let Some(expected) = when.get("equals") {
        return json_values_equal(expected, value);
    }
    if let Some(expected) = when.get("truthy").and_then(Value::as_bool) {
        return value_truthy(value) == expected;
    }
    false
}

fn substitute_expr_values(expr: &mut Value, ctx: &ProjectionContext<'_>) {
    if matches!(
        expr.get("kind").and_then(Value::as_str),
        Some("slot" | "item")
    ) && let Some(val) = eval_expr(expr, ctx).and_then(EvalOutcome::into_scalar)
    {
        *expr = json!({"kind": "literal", "value": val});
        return;
    }
    if let Some(obj) = expr.as_object_mut() {
        for value in obj.values_mut() {
            substitute_expr_values(value, ctx);
        }
    } else if let Some(arr) = expr.as_array_mut() {
        for item in arr {
            substitute_expr_values(item, ctx);
        }
    }
}

fn is_ast_node_kind(kind: &str) -> bool {
    matches!(
        kind,
        "element"
            | "fragment"
            | "layer"
            | "text"
            | "branch"
            | "list"
            | "outlet"
            | "placeholder"
            | "instance"
            | "renderFunction"
            | "invoke"
            | "createElement"
    )
}

fn suffix_node_ids(node: &mut Value, suffix: &str) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    let is_node = obj
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(is_ast_node_kind);
    if is_node && let Some(id) = obj.get("id").and_then(Value::as_str) {
        obj.insert("id".into(), Value::String(format!("{id}{suffix}")));
    }
    if let Some(children) = obj.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            suffix_node_ids(child, suffix);
        }
    }
    if let Some(child) = obj.get_mut("child") {
        suffix_node_ids(child, suffix);
    }
    if let Some(arms) = obj.get_mut("arms").and_then(Value::as_array_mut) {
        for arm in arms {
            if let Some(children) = arm.get_mut("children").and_then(Value::as_array_mut) {
                for child in children {
                    suffix_node_ids(child, suffix);
                }
            }
        }
    }
}

fn placeholder_node(id: Value, reason: String, subject: String, location: Value) -> Value {
    json!({
        "kind": "placeholder",
        "id": id,
        "reason": reason,
        "subject": subject,
        "location": location
    })
}

// Deterministically substitute explicit slot bindings, list items, outlet presence,
// style conditions, and declared branches. Unknown or unproven values stay explicit
// placeholder nodes; never evaluate arbitrary app code or invent missing types.
fn project_node(node: &mut Value, ctx: &ProjectionContext<'_>) {
    match node["kind"].as_str() {
        Some("list") => {
            let id = node["id"].clone();
            let list_id = node["id"].as_str().unwrap_or_default().to_owned();
            let location = node["location"].clone();
            if let Some(items) = ctx.list_items.get(&list_id) {
                let template = node
                    .get("children")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut expanded = Vec::with_capacity(items.len() * template.len());
                for (idx, item_val) in items.iter().enumerate() {
                    let mut nested_env = ctx.item_env.clone();
                    nested_env.insert(list_id.clone(), item_val.clone());
                    let nested_ctx = ProjectionContext {
                        bindings: ctx.bindings,
                        slot_presence: ctx.slot_presence,
                        slot_names: ctx.slot_names,
                        list_items: ctx.list_items,
                        item_env: nested_env,
                    };
                    let suffix = format!("#{idx}");
                    for child_template in &template {
                        let mut child = child_template.clone();
                        project_node(&mut child, &nested_ctx);
                        suffix_node_ids(&mut child, &suffix);
                        expanded.push(child);
                    }
                }
                *node = json!({
                    "kind": "fragment",
                    "id": id,
                    "children": expanded,
                    "location": location
                });
            } else {
                let subject = node
                    .get("item")
                    .and_then(Value::as_str)
                    .unwrap_or("list")
                    .to_owned();
                *node =
                    placeholder_node(id, format!("unproven list: {subject}"), subject, location);
            }
            return;
        }
        Some("outlet") => {
            let id = node["id"].clone();
            let location = node["location"].clone();
            let slot_id = node["slot"].as_str().unwrap_or_default();
            if ctx.slot_presence.get(slot_id) == Some(&false) {
                *node = json!({
                    "kind": "fragment",
                    "id": id,
                    "children": [],
                    "location": location
                });
            } else {
                let label = ctx
                    .slot_names
                    .get(slot_id)
                    .cloned()
                    .unwrap_or_else(|| slot_id.to_owned());
                *node = placeholder_node(id, format!("slot {label} (present)"), label, location);
            }
            return;
        }
        Some("branch") => {
            let id = node["id"].clone();
            let location = node["location"].clone();
            if let Some(outcome) = eval_expr(&node["on"], ctx) {
                let val = outcome.into_branch_value();
                let matched = node
                    .get("arms")
                    .and_then(Value::as_array)
                    .and_then(|arms| {
                        arms.iter()
                            .find(|arm| arm_matches(&arm["when"], &val))
                            .and_then(|arm| arm.get("children"))
                            .cloned()
                    })
                    .unwrap_or_else(|| json!([]));
                *node = json!({
                    "kind": "fragment",
                    "id": id,
                    "children": matched,
                    "location": location
                });
            } else {
                let subject = expr_subject(&node["on"], ctx);
                *node =
                    placeholder_node(id, format!("unproven branch: {subject}"), subject, location);
                return;
            }
        }
        Some("text") => {
            let id = node["id"].clone();
            let id_str = node["id"].as_str().unwrap_or("text").to_owned();
            let location = node["location"].clone();
            let parts = node
                .get("parts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut resolved_parts: Vec<Value> = Vec::with_capacity(parts.len());
            let mut segments: Vec<Value> = Vec::new();
            let mut has_unresolved = false;

            let flush_text = |segments: &mut Vec<Value>, resolved_parts: &mut Vec<Value>| {
                if !resolved_parts.is_empty() {
                    let seg_id = format!("{id_str}#t{}", segments.len());
                    segments.push(json!({
                        "kind": "text",
                        "id": seg_id,
                        "parts": std::mem::take(resolved_parts),
                        "location": location
                    }));
                }
            };

            for part in parts {
                if part["kind"] == "literal" {
                    resolved_parts.push(part);
                } else if let Some(val) = eval_expr(&part, ctx).and_then(EvalOutcome::into_scalar) {
                    resolved_parts.push(json!({"kind": "literal", "value": val}));
                } else if matches!(eval_expr(&part, ctx), Some(EvalOutcome::Presence(false))) {
                    // Empty slot produces no text and no placeholder.
                } else {
                    has_unresolved = true;
                    flush_text(&mut segments, &mut resolved_parts);
                    let subject = expr_subject(&part, ctx);
                    let seg_id = format!("{id_str}#p{}", segments.len());
                    segments.push(placeholder_node(
                        Value::String(seg_id),
                        format!("unproven value: {subject}"),
                        subject,
                        location.clone(),
                    ));
                }
            }

            if !has_unresolved {
                node["parts"] = Value::Array(resolved_parts);
            } else {
                flush_text(&mut segments, &mut resolved_parts);
                if segments.len() == 1 {
                    let mut only = segments.remove(0);
                    only["id"] = id;
                    *node = only;
                } else {
                    *node = json!({
                        "kind": "fragment",
                        "id": id,
                        "children": segments,
                        "location": location
                    });
                }
            }
            return;
        }
        _ => {}
    }
    if let Some(styles) = node.get_mut("style").and_then(Value::as_array_mut) {
        for decl in styles {
            if let Some(when) = decl.get_mut("when")
                && let Some(expr) = when.get_mut("expr")
            {
                substitute_expr_values(expr, ctx);
            }
        }
    }
    for child in node
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        project_node(child, ctx);
    }
    if let Some(child) = node.get_mut("child") {
        project_node(child, ctx);
    }
}

fn composite_overlay(screen_root: Value, overlay_root: Value, env: &RenderEnv) -> Value {
    let loc = screen_root
        .get("location")
        .cloned()
        .unwrap_or_else(|| json!({"file":"overlay","line":1,"column":1,"start":0,"end":1}));
    let decl = |property: &str, value: Value| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": "declared-overlay", "location": loc}
        })
    };
    let backdrop = json!({
        "kind": "element",
        "id": "dui:overlay-backdrop",
        "tag": "div",
        "role": "container",
        "location": loc,
        "style": [
            decl("position", json!({"kind": "keyword", "value": "absolute"})),
            decl("top", json!({"kind": "length", "value": 0, "unit": "px"})),
            decl("left", json!({"kind": "length", "value": 0, "unit": "px"})),
            decl("width", json!({"kind": "length", "value": env.width, "unit": "px"})),
            decl("height", json!({"kind": "length", "value": env.height, "unit": "px"})),
            decl("display", json!({"kind": "keyword", "value": "flex"})),
            decl("direction", json!({"kind": "keyword", "value": "column"})),
            decl("alignItems", json!({"kind": "keyword", "value": "center"})),
            decl("justifyContent", json!({"kind": "keyword", "value": "center"})),
            decl("paddingTop", json!({"kind": "length", "value": 24, "unit": "px"})),
            decl("paddingBottom", json!({"kind": "length", "value": 24, "unit": "px"})),
            decl("paddingStart", json!({"kind": "length", "value": 20, "unit": "px"})),
            decl("paddingEnd", json!({"kind": "length", "value": 20, "unit": "px"})),
            decl("boxSizing", json!({"kind": "keyword", "value": "border-box"})),
            decl("background", json!({"kind": "color", "value": "#0f172a99"}))
        ],
        "children": [overlay_root]
    });
    json!({
        "kind": "element",
        "id": "dui:overlay-host",
        "tag": "div",
        "role": "container",
        "location": loc,
        "style": [
            decl("position", json!({"kind": "keyword", "value": "relative"})),
            decl("width", json!({"kind": "length", "value": env.width, "unit": "px"})),
            decl("height", json!({"kind": "length", "value": env.height, "unit": "px"}))
        ],
        "children": [screen_root, backdrop]
    })
}

pub struct Frame {
    pub layout: SharedLayout,
    pub context: SharedPaintContext,
    pub background: u32,
    pub env: RenderEnv,
    pub report: RenderReport,
}

#[derive(Clone)]
pub struct Card {
    id: String,
    metadata: Rc<Value>,
    images: super::images::Images,
    item_schemas: Rc<BTreeMap<String, ItemSchema>>,
    pub name: String,
    pub route: String,
    pub source: String,
    pub states: Vec<DeclaredState>,
    pub active_state: usize,
    pub state_truncation: Option<SourceInputTruncation>,
    pub overlays: Vec<DeclaredOverlay>,
    pub active_overlay: Option<usize>,
    pub choices: Vec<Choice>,
    pub lists: Vec<ListControl>,
    pub frame: Result<Rc<Frame>, String>,
    variants: BTreeMap<String, states::Variant>,
    component: Rc<Value>,
    slot_ids: BTreeSet<String>,
    slot_names: BTreeMap<String, String>,
}

pub fn location(loc: &Value) -> Option<String> {
    Some(format!(
        "{}:{}:{}",
        loc["file"].as_str()?,
        loc["line"].as_u64()?,
        loc["column"].as_u64()?
    ))
}

type ProjectionValues = (
    BTreeMap<String, Value>,
    BTreeMap<String, bool>,
    BTreeMap<String, Vec<Option<Value>>>,
);

impl Card {
    pub fn has_controls(&self) -> bool {
        !self.states.is_empty()
            || !self.overlays.is_empty()
            || !self.choices.is_empty()
            || !self.lists.is_empty()
            || self.state_truncation.is_some()
    }

    pub fn has_interactive_controls(&self) -> bool {
        !self.states.is_empty()
            || !self.overlays.is_empty()
            || !self.choices.is_empty()
            || !self.lists.is_empty()
    }

    pub fn active_state_label(&self) -> Option<&str> {
        self.states.get(self.active_state).map(|s| s.label.as_str())
    }

    pub fn active_state_id(&self) -> Option<&str> {
        self.states.get(self.active_state).map(|s| s.id.as_str())
    }

    pub fn active_overlay_name(&self) -> Option<&str> {
        self.active_overlay
            .and_then(|i| self.overlays.get(i))
            .map(|o| o.name.as_str())
    }

    pub fn active_overlay_id(&self) -> Option<&str> {
        self.active_overlay
            .and_then(|i| self.overlays.get(i))
            .map(|o| o.id.as_str())
    }

    pub fn select_state(&mut self, index: usize) {
        if index < self.states.len() {
            self.active_state = index;
            let state_slots = self.states[index].slots.clone();
            for choice in &mut self.choices {
                if let Some(val) = state_slots.get(&choice.id) {
                    choice.set_if_valid(val);
                }
            }
            for list in &mut self.lists {
                list.restore_source(Some(&self.states[index]));
            }
        }
    }

    pub fn cycle_state(&mut self) {
        if !self.states.is_empty() {
            let next = (self.active_state + 1) % self.states.len();
            self.select_state(next);
        }
    }

    pub fn select_overlay(&mut self, overlay: Option<usize>) {
        self.active_overlay = overlay.filter(|&i| i < self.overlays.len());
    }

    pub fn cycle_overlay(&mut self) {
        if self.overlays.is_empty() {
            self.active_overlay = None;
            return;
        }
        self.active_overlay = match self.active_overlay {
            None => Some(0),
            Some(i) if i + 1 < self.overlays.len() => Some(i + 1),
            Some(_) => None,
        };
    }

    pub fn set_list_count(&mut self, index: usize, count: ListCount) -> bool {
        if let Some(list) = self.lists.get_mut(index) {
            list.set_count(count);
            true
        } else {
            false
        }
    }

    pub fn capture_value_set(
        &self,
        custom_name: Option<&str>,
        fallback_index: usize,
    ) -> SavedValueSet {
        let mut slots = BTreeMap::new();
        for choice in &self.choices {
            if let Some(val) = &choice.current {
                slots.insert(choice.id.clone(), val.clone());
            }
        }
        let mut list_counts = BTreeMap::new();
        for list in &self.lists {
            if list.user_override {
                list_counts.insert(list.id.clone(), list.count);
            }
        }
        let name = custom_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Set {fallback_index}"));
        let id = slugify(&name, fallback_index);
        SavedValueSet {
            id,
            name,
            state: self.active_state_id().map(str::to_owned),
            overlay: self.active_overlay_id().map(str::to_owned),
            slots,
            list_counts,
        }
    }

    pub fn apply_value_set(&mut self, set: &SavedValueSet) {
        if let Some(state_id) = &set.state
            && let Some(idx) = self.states.iter().position(|s| &s.id == state_id)
        {
            self.select_state(idx);
        }
        if let Some(overlay_id) = &set.overlay {
            let idx = self.overlays.iter().position(|o| &o.id == overlay_id);
            self.select_overlay(idx);
        } else {
            self.select_overlay(None);
        }
        for choice in &mut self.choices {
            if let Some(val) = set.slots.get(&choice.id) {
                choice.set_if_valid(val);
            }
        }
        for list in &mut self.lists {
            if let Some(&count) = set.list_counts.get(&list.id) {
                list.set_count(count);
            } else {
                list.restore_source(self.states.get(self.active_state));
            }
        }
    }

    pub fn matches_value_set(&self, set: &SavedValueSet) -> bool {
        if set.state.as_deref() != self.active_state_id() {
            return false;
        }
        if set.overlay.as_deref() != self.active_overlay_id() {
            return false;
        }
        for choice in &self.choices {
            if set.slots.get(&choice.id) != choice.current.as_ref() {
                return false;
            }
        }
        if set.list_counts.len() != self.lists.iter().filter(|list| list.user_override).count() {
            return false;
        }
        for list in &self.lists {
            if set.list_counts.get(&list.id).copied() != list.user_override.then_some(list.count) {
                return false;
            }
        }
        true
    }

    fn effective_projection(&self) -> ProjectionValues {
        let mut bindings = BTreeMap::new();
        let mut slot_presence = BTreeMap::new();
        if let Some(state) = self.states.get(self.active_state) {
            for (k, v) in &state.slots {
                bindings.insert(k.clone(), v.clone());
            }
        }
        for choice in &self.choices {
            if let Some(val) = &choice.current {
                match choice.kind {
                    ChoiceKind::SlotPresence => {
                        let present = val.as_str() != Some("empty");
                        slot_presence.insert(choice.id.clone(), present);
                    }
                    ChoiceKind::Boolean | ChoiceKind::Enum => {
                        bindings.insert(choice.id.clone(), val.clone());
                    }
                }
            }
        }
        let mut list_items = BTreeMap::new();
        for list in &self.lists {
            let bound_arr = list.source_items(self.states.get(self.active_state));
            let items: Vec<Option<Value>> = if !list.user_override
                && let Some(arr) = bound_arr
            {
                arr.iter().cloned().map(Some).collect()
            } else {
                let target = list.count.count();
                (0..target)
                    .map(|idx| {
                        if let Some(existing) = bound_arr.and_then(|arr| arr.get(idx)) {
                            Some(existing.clone())
                        } else {
                            generate_mock_value(
                                &list.item_type,
                                &self.item_schemas,
                                &list.item_name,
                                idx + 1,
                                0,
                            )
                        }
                    })
                    .collect()
            };
            if let Some(slot_id) = &list.source_slot {
                let arr: Vec<Value> = items
                    .iter()
                    .map(|entry| entry.clone().unwrap_or(Value::Null))
                    .collect();
                bindings.insert(slot_id.clone(), Value::Array(arr));
            }
            list_items.insert(list.id.clone(), items);
        }
        (bindings, slot_presence, list_items)
    }

    pub(crate) fn model(&self, env: &RenderEnv) -> Value {
        let state = self.executed_state();
        let mut model = (**state.map_or(&self.metadata, |s| &s.metadata)).clone();
        let mut component = (**state.map_or(&self.component, |s| &s.component)).clone();
        let (bindings, slot_presence, list_items) = self.effective_projection();
        let ctx = ProjectionContext {
            bindings: &bindings,
            slot_presence: &slot_presence,
            slot_names: &self.slot_names,
            list_items: &list_items,
            item_env: BTreeMap::new(),
        };
        project_node(&mut component["root"], &ctx);
        if let Some(ov_idx) = self.active_overlay
            && let Some(overlay) = self.overlays.get(ov_idx)
        {
            let mut overlay_root = overlay.component["root"].clone();
            project_node(&mut overlay_root, &ctx);
            let base_root = component["root"].take();
            component["root"] = composite_overlay(base_root, overlay_root, env);
        }
        model["components"] = Value::Array(vec![component]);
        model
    }

    fn layout(&self, env: &RenderEnv, window: &Window) -> Result<Rc<Frame>, String> {
        let model = self.model(env);
        let env = render_env_for_model(&model, env);
        let layout = layout_shared(&model, &env, None, window.text_system().clone())?;
        let mut context = layout
            .paint_context(&model, &env)
            .ok_or("Missing paint context")?;
        context.archive_only = true;
        for (name, bytes) in &self
            .executed_state()
            .map_or(&self.images, |s| &s.images)
            .assets
        {
            context.insert_image_asset(name.clone(), bytes.clone());
        }
        let mut report = analyze_model(&model, &env);
        crate::report_layout(&mut report, &layout.tree);
        crate::glyph_smoothing::report_in_shared_window(&model, &mut report);
        context.report_unloaded_images(&env, &mut report);
        layout.report_page_fonts(&mut report);
        let background = canvas_background(&model, &env);
        Ok(Rc::new(Frame {
            layout,
            context,
            env,
            background,
            report,
        }))
    }
}

mod states;
pub use states::StateRequest;

type ViewportSize = (u32, u32);

struct ViewportCard {
    variants: BTreeMap<String, states::Variant>,
    metadata: Rc<Value>,
    images: super::images::Images,
    component: Rc<Value>,
}

#[derive(Default)]
pub struct Archive {
    pub(super) active_viewport: Option<ViewportSize>,
    other_viewports: BTreeMap<ViewportSize, Vec<ViewportCard>>,
    pub(super) deferred: BTreeSet<ViewportSize>,
    pub cards: Vec<Card>,
    pub edges: Vec<(usize, usize)>,
    pub present_edges: Vec<(usize, usize)>,
    pub diff: Option<DiffReport>,
    pub comments: CommentList,
    pub source_inputs_truncation: Option<SourceInputTruncation>,
}

impl Archive {
    pub(super) fn read_member(text: &str, path: &str) -> Result<Self, String> {
        let mut archive = Self::read(text)?;
        if let Some((dir, _)) = path.rsplit_once('/') {
            for card in &mut archive.cards {
                card.images.base = format!("{dir}/");
            }
        }
        Ok(archive)
    }

    pub async fn load_images(&mut self, mut read: impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>) {
        let mut cache = super::images::Cache::default();
        for card in &mut self.cards {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
        for card in self.other_viewports.values_mut().flatten() {
            card.images
                .load(&card.component, &mut cache, &mut read)
                .await;
        }
        if let Some(card) = self.cards.first() {
            super::page_font_files::load(&card.metadata, &card.images.base, &mut cache, &mut read)
                .await;
        }
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let mut model = SourceModel::from_json(text).map_err(|errors| {
            errors
                .first()
                .map(|e| format!("{} {}", e.pointer, e.message))
                .unwrap_or_else(|| "Invalid archive".into())
        })?;
        let mut edges = Vec::new();
        let mut present_edges = Vec::new();
        for entry in model.screen_edges() {
            let Some(edge) = model.edges.iter().find(|e| e.id == entry.edge) else {
                continue;
            };
            let Some(from) = model.screens.iter().position(|s| s.id == entry.from) else {
                continue;
            };
            let EdgeTarget::Screen { screen } = &edge.to else {
                continue;
            };
            let Some(to) = model.screens.iter().position(|s| s.id == *screen) else {
                continue;
            };
            edges.push((from, to));
            match edge.kind {
                EdgeKind::Present => present_edges.push((from, to)),
                EdgeKind::Link | EdgeKind::Navigate => {}
            }
        }
        let item_schemas: Rc<BTreeMap<String, ItemSchema>> = Rc::new(
            model
                .item_schemas
                .iter()
                .map(|schema| (schema.id.clone(), schema.clone()))
                .collect(),
        );
        // The adapter layout and style APIs both resolve the first component.
        // Share document facts and project only the current screen into that position.
        let screens = std::mem::take(&mut model.screens);
        let components = std::mem::take(&mut model.components);
        model.edges.clear();
        let mut metadata = serde_json::to_value(&model).map_err(|e| e.to_string())?;
        for key in ["components", "screens", "edges"] {
            metadata[key] = json!([]);
        }
        let metadata = Rc::new(metadata);
        drop(model);
        // Release each typed tree after its last screen has been converted.
        let mut remaining = BTreeMap::new();
        for screen in &screens {
            *remaining.entry(&screen.component).or_insert(0usize) += 1;
        }
        let mut components_by_id: BTreeMap<String, dui_core::source_model::Component> =
            components.into_iter().map(|c| (c.id.clone(), c)).collect();
        let mut cards = Vec::with_capacity(screens.len());
        for screen in &screens {
            let component = components_by_id
                .get(&screen.component)
                .ok_or("Missing screen component")?;
            let loc = &screen.location;
            let mut branch_vals = BTreeMap::new();
            let mut outlet_slots = BTreeSet::new();
            let mut lists = Vec::new();
            collect_node_facts(
                &component.root,
                &component.slots,
                &item_schemas,
                &mut branch_vals,
                &mut outlet_slots,
                &mut lists,
            );
            let slot_ids = component.slots.iter().map(|s| s.id.clone()).collect();
            let slot_names = component
                .slots
                .iter()
                .map(|s| (s.id.clone(), s.name.clone()))
                .collect();
            let choices = component
                .slots
                .iter()
                .filter_map(|slot| {
                    let vals = branch_vals.get(&slot.id).map_or(&[][..], Vec::as_slice);
                    Choice::new(slot, vals, &outlet_slots)
                })
                .collect();
            cards.push(Card {
                id: screen.id.clone(),
                metadata: metadata.clone(),
                images: Default::default(),
                item_schemas: item_schemas.clone(),
                name: screen.name.clone(),
                route: screen
                    .route
                    .clone()
                    .or_else(|| screen.route_template.clone())
                    .unwrap_or_else(|| screen.name.clone()),
                source: format!("{}:{}:{}", loc.file, loc.line, loc.column),
                states: vec![],
                active_state: 0,
                variants: BTreeMap::new(),
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                choices,
                lists,
                component: Rc::new(serde_json::to_value(component).map_err(|e| e.to_string())?),
                frame: Err("Awaiting layout".into()),
                slot_ids,
                slot_names,
            });
            if let Some(count) = remaining.get_mut(&screen.component) {
                *count -= 1;
                if *count == 0 {
                    components_by_id.remove(&screen.component);
                }
            }
        }
        let mut archive = Self {
            cards,
            edges,
            present_edges,
            diff: None,
            comments: CommentList::default(),
            source_inputs_truncation: None,
            active_viewport: None,
            other_viewports: BTreeMap::new(),
            deferred: BTreeSet::new(),
        };
        archive.link_declared_overlays();
        Ok(archive)
    }

    fn link_declared_overlays(&mut self) {
        let mut overlay_pairs: Vec<(usize, usize)> = self.present_edges.clone();
        for (idx, card) in self.cards.iter().enumerate() {
            if let Some((parent_route, _)) = card.route.split_once("#overlay:")
                && let Some(parent_idx) = self.cards.iter().position(|c| c.route == parent_route)
                && !overlay_pairs.contains(&(parent_idx, idx))
            {
                overlay_pairs.push((parent_idx, idx));
            }
        }
        for (from, to) in overlay_pairs {
            if from == to || self.cards[to].component.is_null() {
                continue;
            }
            let target = &self.cards[to];
            let overlay = DeclaredOverlay {
                id: target.id.clone(),
                name: target.name.clone(),
                route: target.route.clone(),
                component: target.component.clone(),
            };
            if !self.cards[from].overlays.iter().any(|o| o.id == overlay.id) {
                self.cards[from].overlays.push(overlay);
            }
        }
    }

    pub fn attach_source_inputs(&mut self, inputs: &SourceInputs) {
        self.source_inputs_truncation = inputs.truncation.clone();
        let default_name = inputs
            .default_state
            .as_deref()
            .unwrap_or("default")
            .to_owned();
        for card in &mut self.cards {
            card.state_truncation = None;
            if card.slot_ids.is_empty() {
                continue;
            }
            if let Some(trunc) = &inputs.truncation {
                let card_omitted: Vec<OmittedVariant> = trunc
                    .omitted
                    .iter()
                    .filter(|entry| card.slot_ids.contains(&entry.slot))
                    .cloned()
                    .collect();
                if !card_omitted.is_empty() {
                    card.state_truncation = Some(SourceInputTruncation {
                        message: trunc.message.clone(),
                        kept_count: trunc.kept_count,
                        omitted_count: card_omitted.len(),
                        omitted_unlisted_count: trunc.omitted_unlisted_count,
                        omitted: card_omitted,
                    });
                }
            }
            let mut declared = Vec::new();
            let mut measured = Vec::new();
            let mut mocks = Vec::new();
            let mut has_non_default = false;
            for (name, state) in &inputs.states {
                let touches = state.slots.keys().any(|k| card.slot_ids.contains(k));
                if !touches && name != &default_name && name != "default" {
                    continue;
                }
                let resolved_slots = inputs.resolve_slots(name);
                let scoped_slots: BTreeMap<String, Value> = resolved_slots
                    .into_iter()
                    .filter(|(k, _)| card.slot_ids.contains(k))
                    .collect();
                if scoped_slots.is_empty() && name != &default_name && name != "default" {
                    continue;
                }
                let provenance: Vec<String> = state
                    .slot_provenance
                    .iter()
                    .filter(|(k, _)| card.slot_ids.contains(*k))
                    .map(|(_, v)| v.clone())
                    .collect();
                let is_mock = name.starts_with("mock:");
                let is_measured = is_mock
                    && !name.starts_with("mock:combined-")
                    && !provenance.is_empty()
                    && provenance.iter().all(|p| p.starts_with("measured: "));
                let entry = DeclaredState {
                    id: name.clone(),
                    label: name.strip_prefix("mock:").unwrap_or(name).replace('-', " "),
                    is_measured,
                    is_mock,
                    slots: scoped_slots,
                    provenance,
                };
                if name == &default_name {
                    declared.insert(0, entry);
                } else if is_measured {
                    has_non_default = true;
                    measured.push(entry);
                } else if is_mock {
                    has_non_default = true;
                    mocks.push(entry);
                } else if name != "default" {
                    has_non_default = true;
                    declared.push(entry);
                }
            }
            if !has_non_default && declared.len() <= 1 {
                continue;
            }
            if declared.is_empty() {
                declared.push(DeclaredState {
                    id: default_name.clone(),
                    label: default_name.clone(),
                    is_measured: false,
                    is_mock: false,
                    slots: BTreeMap::new(),
                    provenance: vec![],
                });
            }
            declared.extend(measured);
            declared.extend(mocks);
            card.states = declared;
            card.select_state(0);
        }
    }

    pub fn attach_diff(&mut self, diff: DiffReport) {
        self.diff = Some(diff);
    }

    pub fn attach_comments(&mut self, comments: CommentList) {
        self.comments = comments;
    }

    fn match_screen(&self, screen: &Value, id: &str, route: &str) -> Option<&Card> {
        let component = screen["component"].as_str();
        let mut candidates = self
            .cards
            .iter()
            .filter(|card| component.is_none_or(|c| card.component["id"] == c));
        if let Some(exact) = candidates.clone().find(|c| c.id == id) {
            return Some(exact);
        }
        // A route may be shared by multiple states. Do not pick an arbitrary one.
        let mut same_route = candidates.clone().filter(|c| c.route == route);
        if let Some(first) = same_route.next() {
            return same_route.next().is_none().then_some(first);
        }
        let only = candidates.next()?;
        (candidates.next().is_none()
            && (component.is_some()
                || screen["sourceModel"].is_string()
                || screen["expandedModel"].is_string()))
        .then_some(only)
    }

    /// Graph and Pages overview projections both preserve screen order and IDs.
    /// Only validated source models supply paint data, even for verified captures.
    pub fn from_run(
        index: &Value,
        models: &BTreeMap<String, Result<Self, String>>,
    ) -> Result<Self, String> {
        let graph = index.get("nodes").is_some();
        let screens = index[if graph { "nodes" } else { "screens" }]
            .as_array()
            .ok_or("Missing run screens")?;
        let links = index[if graph { "edges" } else { "links" }]
            .as_array()
            .ok_or("Missing run links")?;
        let mut ids = BTreeMap::new();
        let mut cards = Vec::new();
        for screen in screens.iter().filter(|s| !graph || s["kind"] == "screen") {
            let id = screen["id"].as_str().ok_or("Missing screen id")?;
            if ids.insert(id, cards.len()).is_some() {
                return Err(format!("Duplicate screen {id}"));
            }
            let route = screen[if graph { "label" } else { "path" }]
                .as_str()
                .ok_or("Missing screen path")?;
            let paths = super::load::model_paths(index, screen);
            let mut available = paths.iter().filter_map(|path| models.get(path));
            let model = available
                .clone()
                .find(|m| m.is_ok())
                .or_else(|| available.next_back());
            let matched = model
                .and_then(|r| r.as_ref().ok())
                .and_then(|archive| archive.match_screen(screen, id, route));
            if let Some(card) = matched {
                let mut card = card.clone();
                card.route = route.to_owned();
                if let Some(name) = screen["name"].as_str() {
                    card.name = name.to_owned();
                }
                cards.push(card);
                continue;
            }
            let cell = if graph {
                ["overview", "cells"]
                    .into_iter()
                    .filter_map(|key| index[key].as_array())
                    .flatten()
                    .find(|cell| cell["path"] == route)
            } else {
                screen["entries"]
                    .as_array()
                    .and_then(|v| v.first())
                    .or_else(|| screen["cells"].as_array()?.first())
            };
            let reason = match model {
                Some(Err(error)) => format!("Source model unavailable · {error}"),
                _ => "No matching source model · unverified · not-rendered".to_owned(),
            };
            let mut message = format!("Unrenderable · {reason}");
            if let Some(cell) = cell
                && matches!(cell["status"].as_str(), Some("unverified" | "unrenderable"))
            {
                message.push_str(&format!(
                    " · {} · {}",
                    cell["status"].as_str().unwrap_or_default(),
                    cell["reason"].as_str().unwrap_or("No reason recorded")
                ));
            }
            cards.push(Card {
                id: id.into(),
                name: screen["name"].as_str().unwrap_or(route).into(),
                route: route.into(),
                source: location(&screen[if graph { "location" } else { "sourceLocation" }])
                    .unwrap_or_default(),
                states: vec![],
                active_state: 0,
                variants: BTreeMap::new(),
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                frame: Err(message),
                component: Rc::new(Value::Null),
                metadata: Rc::default(),
                images: Default::default(),
                item_schemas: Rc::default(),
                choices: vec![],
                lists: vec![],
                slot_ids: BTreeSet::new(),
                slot_names: BTreeMap::new(),
            });
        }
        let mut edges = Vec::new();
        let mut present_edges = Vec::new();
        for link in links.iter().filter(|e| !graph || e["kind"] == "linksTo") {
            let endpoint = |key: &str| {
                link[key]
                    .as_str()
                    .and_then(|id| ids.get(id))
                    .copied()
                    .ok_or("Invalid run link")
            };
            let pair = (endpoint("source")?, endpoint("target")?);
            edges.push(pair);
            if link["navigationKind"].as_str() == Some("present")
                || link["origin"].as_str() == Some("overlay")
            {
                present_edges.push(pair);
            }
        }
        let mut archive = Self {
            cards,
            edges,
            present_edges,
            diff: index
                .get("diff")
                .filter(|v| v.is_object())
                .and_then(|v| DiffReport::from_value(v).ok()),
            comments: index
                .get("comments")
                .filter(|v| v.is_object() || v.is_array())
                .and_then(|v| CommentList::from_value(v).ok())
                .unwrap_or_default(),
            source_inputs_truncation: None,
            active_viewport: None,
            other_viewports: BTreeMap::new(),
            deferred: BTreeSet::new(),
        };
        archive.link_declared_overlays();
        if let Some(inline_inputs) = index.get("sourceInputs").filter(|v| v.is_object())
            && let Ok(inputs) = SourceInputs::from_value(inline_inputs)
        {
            archive.attach_source_inputs(&inputs);
        }
        Ok(archive)
    }

    pub(super) fn add_viewport(
        &mut self,
        size: ViewportSize,
        variant: Option<Self>,
    ) -> Result<(), String> {
        let Some(variant) = variant else {
            if self.active_viewport.replace(size).is_some() {
                return Err("Duplicate primary viewport".into());
            }
            return Ok(());
        };
        if variant.cards.len() != self.cards.len() {
            return Err("Viewport screen count mismatch".into());
        }
        let mut by_id: BTreeMap<_, _> = variant
            .cards
            .into_iter()
            .map(|card| (card.id.clone(), card))
            .collect();
        let mut models = Vec::with_capacity(self.cards.len());
        for card in &self.cards {
            let other = by_id
                .remove(&card.id)
                .ok_or_else(|| format!("Missing viewport screen {}", card.id))?;
            if (variant.active_viewport.is_some() && other.route != card.route)
                || other.component["id"] != card.component["id"]
                || other.slot_ids != card.slot_ids
            {
                return Err(format!("Viewport component mismatch for {}", card.id));
            }
            models.push(ViewportCard {
                variants: other.variants,
                metadata: other.metadata,
                images: other.images,
                component: other.component,
            });
        }
        self.other_viewports.insert(size, models);
        Ok(())
    }

    pub(super) fn select_viewport(&mut self, env: &RenderEnv) -> Result<(), String> {
        let Some(active) = self.active_viewport else {
            return Ok(());
        };
        let size = (env.width as u32, env.height as u32);
        if size.0 as f32 != env.width || size.1 as f32 != env.height {
            return Err("No expansion for fractional viewport".into());
        }
        if size == active {
            return Ok(());
        }
        let mut next = self
            .other_viewports
            .remove(&size)
            .ok_or_else(|| format!("No expansion for {}×{}", size.0, size.1))?;
        for (card, model) in self.cards.iter_mut().zip(&mut next) {
            if !card.variants.is_empty() || !model.variants.is_empty() {
                card.select_state(0);
            }
            std::mem::swap(&mut card.variants, &mut model.variants);
            std::mem::swap(&mut card.images, &mut model.images);
            std::mem::swap(&mut card.metadata, &mut model.metadata);
            std::mem::swap(&mut card.component, &mut model.component);
            card.overlays.clear();
        }
        self.link_declared_overlays();
        self.other_viewports.insert(active, next);
        self.active_viewport = Some(size);
        Ok(())
    }

    pub fn layout(&mut self, env: &RenderEnv, window: &Window, only: Option<usize>) {
        if let Err(reason) = self.select_viewport(env) {
            for card in &mut self.cards {
                card.frame = Err(format!("Unrenderable · {reason}"));
            }
            return;
        }
        for (i, card) in self.cards.iter_mut().enumerate() {
            if !card.component.is_null() && only.is_none_or(|n| n == i) {
                card.frame = card
                    .layout(env, window)
                    .map_err(|e| format!("Unrenderable · {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_rebinds_one_screen_without_mutating_archive() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&super::super::demo()).expect("valid demo");
        let card = &mut archive.cards[3];
        let before = card.model(&env);
        card.choices[0].cycle();
        let after = card.model(&env);
        let part = "/components/0/root/children/4/children/0/parts/0/value";
        assert_eq!(before.pointer(part), Some(&json!("Day pass")));
        assert_eq!(after.pointer(part), Some(&json!("Weekend pass")));
        assert_eq!(archive.cards[0].choices[0].current, Some(json!("Day pass")));
        assert_eq!(archive.edges.len(), 32);
        assert!(archive.edges.contains(&(3, 4)));
        assert!(!archive.edges.contains(&(4, 5)));
    }

    #[test]
    fn bad_version_is_rejected() {
        assert!(
            Archive::read(
                &include_str!("../../fixtures/basic.json")
                    .replace("\"schemaVersion\": 1", "\"schemaVersion\": 2")
            )
            .is_err()
        );
    }

    #[test]
    fn run_projects_only_declared_screens_and_links() {
        let archive = Archive::read(&super::super::demo()).expect("demo");
        let models = BTreeMap::from([("source-model.json".into(), Ok(archive))]);
        let graph = json!({
            "sourceModel":"source-model.json",
            "nodes":[
                {"kind":"screen","id":"screen:15","label":"/seoul","component":"component:15"},
                {"kind":"component","id":"other"},
                {"kind":"screen","id":"missing","label":"/unknown"}
            ],
            "edges":[{"kind":"linksTo","source":"missing","target":"screen:15"}],
            "overview":[{"path":"/unknown","status":"unverified","reason":"not-rendered","image":"capture.png"}]
        });
        let run = Archive::from_run(&graph, &models).expect("graph");
        assert_eq!(run.cards.len(), 2);
        assert_eq!(run.cards[0].name, "서울 Explore");
        assert_eq!(run.cards[0].route, "/seoul");
        assert_eq!(run.edges, [(1, 0)]);
        assert!(run.cards[1].component.is_null());
        assert!(
            run.cards[1]
                .frame
                .as_ref()
                .is_err_and(|e| e.contains("unverified · not-rendered"))
        );
    }

    #[test]
    fn pages_overview_keeps_per_screen_model_and_failure_separate() {
        let archive = Archive::read(include_str!("../../fixtures/basic.json")).expect("fixture");
        let models = BTreeMap::from([
            ("a/source-model.json".into(), Ok(archive)),
            ("b/source-model.json".into(), Err("HTTP 404".into())),
        ]);
        let mut overview = json!({
            "screens":[{"id":"a","path":"/a","sourceModel":"a/source-model.json"},
                       {"id":"b","path":"/b","sourceModel":"b/source-model.json"}],
            "links":[{"source":"a","target":"b"}]
        });
        let run = Archive::from_run(&overview, &models).expect("overview");
        assert_eq!(run.cards[0].component["id"], "component:App");
        assert!(
            run.cards[1]
                .frame
                .as_ref()
                .is_err_and(|e| e.contains("HTTP 404"))
        );
        assert_eq!(run.edges, [(0, 1)]);
        overview["links"][0]["target"] = json!("unknown");
        assert!(Archive::from_run(&overview, &models).is_err());
    }

    #[test]
    fn declared_states_and_branches_switch_and_never_invent_states() {
        let loc = json!({"file":"App.tsx","line":1,"column":1,"start":0,"end":1});
        let model = json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0.1.0"},
            "files": [{"path": "App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [
                {"id": "screen:about", "name": "About", "route": "/about", "component": "comp:about", "origin": "syntax", "location": loc},
                {"id": "screen:modal", "name": "Filter modal", "route": "/orders#overlay:filter", "component": "comp:modal", "origin": "syntax", "location": loc},
                {"id": "screen:orders", "name": "Orders", "route": "/orders", "component": "comp:orders", "origin": "syntax", "location": loc}
            ],
            "components": [
                {
                    "id": "comp:about",
                    "name": "About",
                    "location": loc,
                    "root": {"kind": "element", "id": "node:about", "tag": "div", "role": "container", "location": loc}
                },
                {
                    "id": "comp:modal",
                    "name": "Filter modal",
                    "location": loc,
                    "root": {"kind": "element", "id": "node:modal", "tag": "dialog", "role": "container", "location": loc}
                },
                {
                    "id": "comp:orders",
                    "name": "Orders",
                    "location": loc,
                    "slots": [
                        {
                            "id": "slot:status",
                            "name": "status",
                            "kind": "local",
                            "type": {"kind": "unknown", "text": "\"ready\" | \"empty\""},
                            "initial": {"kind": "literal", "value": "ready"},
                            "origin": "syntax",
                            "location": loc
                        }
                    ],
                    "root": {
                        "kind": "element",
                        "id": "node:root",
                        "tag": "div",
                        "role": "container",
                        "location": loc,
                        "children": [
                            {
                                "kind": "branch",
                                "id": "node:branch",
                                "on": {"kind": "slot", "slot": "slot:status"},
                                "location": loc,
                                "arms": [
                                    {"when": {"equals": "ready"}, "children": [{"kind": "text", "id": "t:ready", "parts": [{"kind": "literal", "value": "Ready list"}], "location": loc}]},
                                    {"when": {"equals": "empty"}, "children": [{"kind": "text", "id": "t:empty", "parts": [{"kind": "literal", "value": "Empty list"}], "location": loc}]}
                                ]
                            }
                        ]
                    }
                }
            ],
            "edges": [
                {"id": "edge:present", "from": "node:root", "kind": "present", "to": {"kind": "screen", "screen": "screen:modal"}, "origin": "syntax", "location": loc}
            ]
        });
        let mut archive = Archive::read(&model.to_string()).expect("archive");
        let inputs = SourceInputs::parse(
            r#"{
              "defaultState": "default",
              "states": {
                "default": {"slots": {"slot:status": "ready"}},
                "empty": {"slots": {"slot:status": "empty"}}
              }
            }"#,
        )
        .expect("inputs");
        archive.attach_source_inputs(&inputs);
        let env = RenderEnv::default();

        // About (index 0) has no declared states, slots, or overlays — none invented!
        assert!(!archive.cards[0].has_controls());
        assert!(archive.cards[0].states.is_empty());
        assert!(archive.cards[0].overlays.is_empty());

        // Orders (index 2) has declared states, slot choices, and declared overlay.
        assert_eq!(archive.cards[2].states.len(), 2);
        assert_eq!(archive.cards[2].choices.len(), 1);
        assert_eq!(archive.cards[2].overlays.len(), 1);
        assert_eq!(archive.cards[2].overlays[0].name, "Filter modal");

        // Switching declared state rewrites the branch arm deterministically.
        let before = archive.cards[2].model(&env);
        assert_eq!(
            before.pointer("/components/0/root/children/0/children/0/parts/0/value"),
            Some(&json!("Ready list"))
        );
        archive.cards[2].cycle_state();
        assert_eq!(archive.cards[2].active_state_label(), Some("empty"));
        let after = archive.cards[2].model(&env);
        assert_eq!(
            after.pointer("/components/0/root/children/0/children/0/parts/0/value"),
            Some(&json!("Empty list"))
        );

        // Activating declared overlay composites the declared modal over the screen.
        archive.cards[2].cycle_overlay();
        assert_eq!(archive.cards[2].active_overlay_name(), Some("Filter modal"));
        let overlaid = archive.cards[2].model(&env);
        assert_eq!(
            overlaid.pointer("/components/0/root/id"),
            Some(&json!("dui:overlay-host"))
        );
        assert_eq!(
            overlaid.pointer("/components/0/root/children/1/children/0/id"),
            Some(&json!("node:modal"))
        );
    }

    #[test]
    fn source_inputs_orders_declared_measured_mocks_and_surfaces_truncation() {
        let loc = json!({"file":"App.tsx","line":1,"column":1,"start":0,"end":1});
        let model = json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0.1.0"},
            "files": [{"path": "App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [
                {"id": "screen:list", "name": "List", "route": "/list", "component": "comp:list", "origin": "syntax", "location": loc}
            ],
            "components": [
                {
                    "id": "comp:list",
                    "name": "List",
                    "location": loc,
                    "slots": [
                        {
                            "id": "slot:alpha",
                            "name": "alpha",
                            "kind": "external",
                            "type": {"kind": "boolean"},
                            "origin": "syntax",
                            "location": loc
                        },
                        {
                            "id": "slot:zetaWidth",
                            "name": "zetaWidth",
                            "kind": "external",
                            "type": {"kind": "enum", "values": ["wide", "mobile"]},
                            "origin": "syntax",
                            "location": loc
                        },
                        {
                            "id": "slot:status",
                            "name": "status",
                            "kind": "local",
                            "type": {"kind": "string"},
                            "origin": "syntax",
                            "location": loc
                        }
                    ],
                    "root": {"kind": "element", "id": "node:root", "tag": "div", "role": "container", "location": loc}
                }
            ]
        });
        let mut archive = Archive::read(&model.to_string()).expect("archive");
        let inputs = SourceInputs::parse(
            r#"{
              "defaultState": "review",
              "states": {
                "default": {"slots": {"slot:status": "init"}},
                "review": {"slots": {"slot:status": "reviewed"}},
                "empty": {"slots": {"slot:status": "empty"}},
                "mock:List.alpha-true": {
                  "slots": {"slot:alpha": true},
                  "provenance": {"slots": {"slot:alpha": "mock: type boolean at App.tsx:1"}}
                },
                "mock:List.zetaWidth-mobile": {
                  "slots": {"slot:zetaWidth": "mobile"},
                  "provenance": {"slots": {"slot:zetaWidth": "measured: type PanelWidth at App.tsx:1"}}
                }
              },
              "diagnostics": {
                "truncated": true,
                "code": "generated-state-budget-exceeded",
                "message": "2 generated state variants omitted due to bounded state budget (2/4 kept)",
                "counts": {
                  "generatedKept": 2,
                  "generatedOmitted": 2
                },
                "omitted": [
                  {
                    "state": "mock:List.alpha-false",
                    "slot": "slot:alpha",
                    "component": "comp:list",
                    "category": "mock-legacy",
                    "reason": "mock-budget-exceeded"
                  },
                  {
                    "state": "mock:Other.hidden-value",
                    "slot": "slot:other",
                    "component": "comp:other",
                    "category": "mock-legacy",
                    "reason": "mock-budget-exceeded"
                  }
                ],
                "omittedUnlistedCount": 0
              }
            }"#,
        )
        .expect("inputs");
        archive.attach_source_inputs(&inputs);

        let card = &archive.cards[0];
        let ids: Vec<&str> = card.states.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "review",
                "empty",
                "mock:List.zetaWidth-mobile",
                "mock:List.alpha-true"
            ],
            "state picker must order declared -> measured controls -> ordinary mocks"
        );
        assert!(card.states[2].is_measured);
        assert!(!card.states[3].is_measured);
        assert!(card.states[3].is_mock);

        let card_trunc = card
            .state_truncation
            .as_ref()
            .expect("card-scoped truncation notice");
        assert_eq!(card_trunc.omitted_count, 1);
        assert_eq!(card_trunc.omitted[0].state, "mock:List.alpha-false");

        let archive_trunc = archive
            .source_inputs_truncation
            .as_ref()
            .expect("archive truncation notice");
        assert_eq!(archive_trunc.omitted_count, 2);
    }

    fn layout_card(card: &Card, env: &RenderEnv) -> dui_layout::BoxTree {
        let model_val = card.model(env);
        let source: SourceModel =
            serde_json::from_value(model_val).expect("projected model is valid SourceModel");
        let component = source.components[0].id.clone();
        let input = dui_layout::LayoutInput {
            component,
            width: env.width as f64,
            height: env.height as f64,
            root_font_size: Some(env.root_font_size as f64),
            font_scale: Some(env.font_scale as f64),
            zoom: None,
            color_scheme: Some(env.color_scheme.clone()),
        };
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        dui_layout::layout_model(&source, &input, &mut measurer).expect("layout succeeds")
    }

    fn find_box<'a>(node: &'a dui_layout::BoxNode, id: &str) -> Option<&'a dui_layout::BoxNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|c| find_box(c, id))
    }

    fn collect_placeholders<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
        if node.get("kind").and_then(Value::as_str) == Some("placeholder") {
            out.push(node);
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                collect_placeholders(child, out);
            }
        }
        if let Some(child) = node.get("child") {
            collect_placeholders(child, out);
        }
    }

    fn interactive_fixture_json() -> String {
        let loc = json!({"file":"Orders.tsx","line":1,"column":1,"start":0,"end":1});
        json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0.1.0"},
            "files": [{"path": "Orders.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [{
                "id": "screen:orders",
                "name": "Orders",
                "route": "/orders",
                "component": "comp:orders",
                "origin": "syntax",
                "location": loc
            }],
            "itemSchemas": [{
                "id": "schema:OrderRow",
                "name": "OrderRow",
                "origin": "syntax",
                "location": loc,
                "fields": [
                    {"name": "title", "type": {"kind": "string"}, "optional": false},
                    {"name": "status", "type": {"kind": "enum", "values": ["open", "shipped"]}, "optional": false},
                    {"name": "secret", "type": {"kind": "unknown", "text": "OpaqueSecret"}, "optional": false}
                ]
            }],
            "components": [{
                "id": "comp:orders",
                "name": "Orders",
                "location": loc,
                "slots": [
                    {
                        "id": "slot:isOpen",
                        "name": "isOpen",
                        "kind": "local",
                        "type": {"kind": "boolean"},
                        "initial": {"kind": "literal", "value": false},
                        "origin": "syntax",
                        "location": loc
                    },
                    {
                        "id": "slot:header",
                        "name": "header",
                        "kind": "prop",
                        "type": {"kind": "node"},
                        "origin": "syntax",
                        "location": loc
                    },
                    {
                        "id": "slot:orders",
                        "name": "orders",
                        "kind": "prop",
                        "type": {"kind": "array", "item": {"kind": "object", "schema": "schema:OrderRow"}},
                        "origin": "syntax",
                        "location": loc
                    },
                    {
                        "id": "slot:opaqueItems",
                        "name": "opaqueItems",
                        "kind": "prop",
                        "type": {"kind": "array", "item": {"kind": "unknown", "text": "UnknownRow"}},
                        "origin": "syntax",
                        "location": loc
                    },
                    {
                        "id": "slot:unproven",
                        "name": "unproven",
                        "kind": "prop",
                        "type": {"kind": "unknown", "text": "Mystery"},
                        "origin": "syntax",
                        "location": loc
                    }
                ],
                "root": {
                    "kind": "element",
                    "id": "el:root",
                    "tag": "div",
                    "role": "container",
                    "location": loc,
                    "style": [
                        {"property": "display", "value": {"kind": "keyword", "value": "flex"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
                        {"property": "direction", "value": {"kind": "keyword", "value": "column"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
                        {"property": "gap", "value": {"kind": "length", "value": 8, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                    ],
                    "children": [
                        {
                            "kind": "outlet",
                            "id": "outlet:header",
                            "slot": "slot:header",
                            "location": loc
                        },
                        {
                            "kind": "branch",
                            "id": "branch:drawer",
                            "on": {"kind": "slot", "slot": "slot:isOpen"},
                            "location": loc,
                            "arms": [
                                {
                                    "when": {"truthy": true},
                                    "children": [{
                                        "kind": "element",
                                        "id": "el:drawer",
                                        "tag": "div",
                                        "role": "container",
                                        "location": loc,
                                        "style": [
                                            {"property": "height", "value": {"kind": "length", "value": 64, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                                        ],
                                        "children": [{
                                            "kind": "text",
                                            "id": "txt:drawer",
                                            "parts": [{"kind": "literal", "value": "Drawer open"}],
                                            "location": loc
                                        }]
                                    }]
                                },
                                {"when": "otherwise", "children": []}
                            ]
                        },
                        {
                            "kind": "element",
                            "id": "el:known-list-wrap",
                            "tag": "div",
                            "role": "container",
                            "location": loc,
                            "style": [
                                {"property": "display", "value": {"kind": "keyword", "value": "flex"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
                                {"property": "direction", "value": {"kind": "keyword", "value": "column"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                            ],
                            "children": [{
                                "kind": "branch",
                                "id": "branch:orders-empty",
                                "on": {
                                    "kind": "binary",
                                    "operator": "===",
                                    "left": {"kind": "slot", "slot": "slot:orders", "path": ["length"]},
                                    "right": {"kind": "literal", "value": 0}
                                },
                                "location": loc,
                                "arms": [
                                    {
                                        "when": {"truthy": true},
                                        "children": [{
                                            "kind": "text",
                                            "id": "txt:empty",
                                            "parts": [{"kind": "literal", "value": "No orders"}],
                                            "location": loc
                                        }]
                                    },
                                    {
                                        "when": "otherwise",
                                        "children": [{
                                            "kind": "list",
                                            "id": "list:orders",
                                            "source": {"kind": "slot", "slot": "slot:orders"},
                                            "item": "order",
                                            "itemType": {"kind": "object", "schema": "schema:OrderRow"},
                                            "location": loc,
                                            "children": [{
                                                "kind": "element",
                                                "id": "el:row",
                                                "tag": "div",
                                                "role": "container",
                                                "location": loc,
                                                "style": [
                                                    {"property": "height", "value": {"kind": "length", "value": 40, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                                                ],
                                                "children": [
                                                    {
                                                        "kind": "text",
                                                        "id": "txt:title",
                                                        "parts": [
                                                            {"kind": "item", "list": "list:orders", "path": ["title"]},
                                                            {"kind": "literal", "value": " · "},
                                                            {"kind": "item", "list": "list:orders", "path": ["status"]}
                                                        ],
                                                        "location": loc
                                                    },
                                                    {
                                                        "kind": "text",
                                                        "id": "txt:secret",
                                                        "parts": [{"kind": "item", "list": "list:orders", "path": ["secret"]}],
                                                        "location": loc
                                                    }
                                                ]
                                            }]
                                        }]
                                    }
                                ]
                            }]
                        },
                        {
                            "kind": "list",
                            "id": "list:opaque",
                            "source": {"kind": "slot", "slot": "slot:opaqueItems"},
                            "item": "opaque",
                            "itemType": {"kind": "unknown", "text": "UnknownRow"},
                            "location": loc,
                            "children": [{
                                "kind": "text",
                                "id": "txt:opaque",
                                "parts": [{"kind": "item", "list": "list:opaque", "path": ["label"]}],
                                "location": loc
                            }]
                        },
                        {
                            "kind": "text",
                            "id": "txt:unproven",
                            "parts": [{"kind": "slot", "slot": "slot:unproven"}],
                            "location": loc
                        }
                    ]
                }
            }]
        })
        .to_string()
    }

    #[test]
    fn toggling_is_open_and_slot_presence_updates_tree_and_geometry() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        // Unknown slot `unproven` must never become a toggleable choice.
        assert!(!card.choices.iter().any(|c| c.id == "slot:unproven"));
        let open_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:isOpen")
            .expect("isOpen boolean toggle");
        let header_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:header")
            .expect("header node slot toggle");
        assert_eq!(card.choices[open_idx].kind, ChoiceKind::Boolean);
        assert_eq!(card.choices[header_idx].kind, ChoiceKind::SlotPresence);

        // Initially isOpen=false => drawer absent from projected model and layout geometry.
        let closed_tree = layout_card(card, &env);
        assert!(find_box(&closed_tree.root, "el:drawer").is_none());
        let closed_model = card.model(&env).to_string();
        assert!(!closed_model.contains("Drawer open"));

        // Toggle isOpen=true => drawer appears with deterministic 64px height in dui-layout.
        assert!(card.choices[open_idx].set_str("true"));
        let open_tree = layout_card(card, &env);
        let drawer_box = find_box(&open_tree.root, "el:drawer").expect("drawer painted");
        assert!((drawer_box.height - 64.0).abs() < 0.5);
        assert!(card.model(&env).to_string().contains("Drawer open"));

        // Toggle header slot from present (explicit placeholder) to empty (removed).
        let present_model = card.model(&env);
        let mut present_placeholders = Vec::new();
        collect_placeholders(
            &present_model["components"][0]["root"],
            &mut present_placeholders,
        );
        assert!(
            present_placeholders
                .iter()
                .any(|p| p["id"] == "outlet:header" && p["subject"] == "header"),
            "present node slot renders explicit placeholder, never invented UI"
        );

        assert!(card.choices[header_idx].set_str("empty"));
        let empty_model = card.model(&env);
        let mut empty_placeholders = Vec::new();
        collect_placeholders(
            &empty_model["components"][0]["root"],
            &mut empty_placeholders,
        );
        assert!(
            !empty_placeholders
                .iter()
                .any(|p| p["id"] == "outlet:header"),
            "empty node slot removes placeholder cleanly"
        );
    }

    #[test]
    fn presets_preserve_source_rows_and_explicit_many_independently() {
        for len in [2, 4] {
            let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
            let card = &mut archive.cards[0];
            let index = card
                .lists
                .iter()
                .position(|l| l.id == "list:orders")
                .expect("orders");
            let slot = card.lists[index].source_slot.clone().expect("slot");
            let rows: Vec<_> = (0..len)
                .map(|n| json!({"title":format!("real-{n}"), "id":100+n}))
                .collect();
            card.states = vec![DeclaredState {
                id: "bound".into(),
                label: "bound".into(),
                is_measured: false,
                is_mock: false,
                slots: BTreeMap::from([(slot, Value::Array(rows.clone()))]),
                provenance: vec![],
            }];
            card.select_state(0);
            let original = card.capture_value_set(None, 1);
            let source: SavedValueSet = serde_json::from_value(json!(original)).expect("reload");
            assert!(source.list_counts.is_empty());
            card.set_list_count(index, ListCount::Many);
            let many = card.capture_value_set(None, 2);
            assert!(!card.matches_value_set(&source));
            card.set_list_count(index, ListCount::Zero);
            card.apply_value_set(&source);
            assert!(card.matches_value_set(&source));
            assert!(!card.matches_value_set(&many));
            assert_eq!(
                card.effective_projection().2["list:orders"],
                rows.into_iter().map(Some).collect::<Vec<_>>()
            );
            card.apply_value_set(&many);
            assert!(card.matches_value_set(&many));
            assert_eq!(card.effective_projection().2["list:orders"].len(), 3);
        }
    }

    #[test]
    fn toggling_list_counts_generates_schema_mocks_and_keeps_unknowns_placeholders() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        let known_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:orders")
            .expect("known schema list");
        let opaque_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:opaque")
            .expect("opaque list");
        assert!(card.lists[known_idx].schema_known);
        assert!(!card.lists[opaque_idx].schema_known);

        // Count = 0 -> orders.length === 0 branch switches to empty state, 0 rows painted.
        assert!(card.set_list_count(known_idx, ListCount::Zero));
        let model_zero = card.model(&env);
        assert!(model_zero.to_string().contains("No orders"));
        let tree_zero = layout_card(card, &env);
        let wrap_zero = find_box(&tree_zero.root, "el:known-list-wrap").expect("wrap 0");
        assert!(find_box(&tree_zero.root, "el:row#0").is_none());

        // Count = 1 -> 1 schema-backed mock item ("mock title 1", "open"), secret stays placeholder.
        assert!(card.set_list_count(known_idx, ListCount::One));
        let model_one = card.model(&env);
        let one_str = model_one.to_string();
        assert!(one_str.contains("mock title 1"));
        assert!(one_str.contains("open"));
        assert!(!one_str.contains("mock title 2"));
        let tree_one = layout_card(card, &env);
        let wrap_one = find_box(&tree_one.root, "el:known-list-wrap").expect("wrap 1");
        assert!(find_box(&tree_one.root, "el:row#0").is_some());
        assert!(find_box(&tree_one.root, "el:row#1").is_none());

        // Unknown field `secret`, unknown list item `opaque`, and unknown slot `unproven` stay placeholders!
        let mut placeholders = Vec::new();
        collect_placeholders(&model_one["components"][0]["root"], &mut placeholders);
        assert!(
            placeholders.iter().any(|p| p["subject"] == "item.secret"),
            "unknown field on known schema must remain an explicit placeholder"
        );
        assert!(
            placeholders.iter().any(|p| p["subject"] == "item.label"),
            "unknown list item type must remain an explicit placeholder"
        );
        assert!(
            placeholders.iter().any(|p| p["subject"] == "unproven"),
            "unknown slot must remain an explicit placeholder"
        );

        // Count = many -> 3 deterministic mock items, painted wrapper height grows strictly (3 * 40 = 120px).
        assert!(card.set_list_count(known_idx, ListCount::Many));
        let model_many = card.model(&env);
        let many_str = model_many.to_string();
        assert!(many_str.contains("mock title 1"));
        assert!(many_str.contains("mock title 2"));
        assert!(many_str.contains("mock title 3"));
        assert!(many_str.contains("shipped"));
        let tree_many = layout_card(card, &env);
        let wrap_many = find_box(&tree_many.root, "el:known-list-wrap").expect("wrap many");
        assert!(find_box(&tree_many.root, "el:row#0").is_some());
        assert!(find_box(&tree_many.root, "el:row#1").is_some());
        assert!(find_box(&tree_many.root, "el:row#2").is_some());
        assert!(wrap_many.height > wrap_one.height);
        assert!(wrap_one.height > wrap_zero.height);
        assert!((wrap_many.height - 120.0).abs() < 0.5);
    }

    #[test]
    fn card_value_sets_capture_persist_reload_and_reapply_deterministically() {
        use super::super::value_sets::ValueSetStore;

        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        let open_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:isOpen")
            .expect("isOpen");
        let known_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:orders")
            .expect("orders list");

        assert!(card.choices[open_idx].set_str("true"));
        assert!(card.set_list_count(known_idx, ListCount::Many));
        let captured = card.capture_value_set(Some("Drawer Open · Many Orders"), 1);
        assert!(card.matches_value_set(&captured));

        let mut store = ValueSetStore::default();
        let id = store.save("demo", &card.route, captured);
        let json = store.to_json().expect("serialize");
        let reloaded = ValueSetStore::from_json(&json).expect("deserialize");
        let saved = reloaded
            .get("demo", &card.route, &id)
            .expect("reloaded value set");

        // Mutate card back to closed + empty, verify geometry changed, then reapply saved set.
        assert!(card.choices[open_idx].set_str("false"));
        assert!(card.set_list_count(known_idx, ListCount::Zero));
        assert!(!card.matches_value_set(saved));
        let closed_tree = layout_card(card, &env);
        assert!(find_box(&closed_tree.root, "el:drawer").is_none());
        assert!(find_box(&closed_tree.root, "el:row#2").is_none());

        card.apply_value_set(saved);
        assert!(card.matches_value_set(saved));
        let restored_tree = layout_card(card, &env);
        assert!(find_box(&restored_tree.root, "el:drawer").is_some());
        assert!(find_box(&restored_tree.root, "el:row#2").is_some());
    }
}

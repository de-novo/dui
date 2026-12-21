use super::evidence::{CommentList, DiffReport};
use crate::{
    RenderEnv, RenderReport, SharedLayout, SharedPaintContext, analyze_model, canvas_background,
    layout_shared, render_env_for_model, shared_paint_context,
};
use dui_core::source_model::{EdgeKind, EdgeTarget, Expr, Match, Node, Slot, SourceModel, TypeRef};
use gpui::Window;
use serde_json::{Value, json};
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
    component: Value,
}

#[derive(Clone)]
pub struct Choice {
    pub name: String,
    pub id: String,
    values: Vec<Value>,
    pub current: Option<Value>,
}

impl Choice {
    fn new(slot: &Slot, branch_values: &[Value]) -> Option<Self> {
        let current = if let Some(Expr::Literal { value }) = &slot.initial {
            Some(value.clone())
        } else {
            None
        };
        let values = match &slot.ty {
            TypeRef::Boolean => vec![json!(false), json!(true)],
            TypeRef::Enum { values } if !values.is_empty() => values.clone(),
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
                collected
            }
            TypeRef::Enum { .. }
            | TypeRef::String
            | TypeRef::Number
            | TypeRef::Array { .. }
            | TypeRef::Object { .. }
            | TypeRef::Node
            | TypeRef::Function
            | TypeRef::Unknown { .. } => return None,
        };
        Some(Self {
            name: slot.name.clone(),
            id: slot.id.clone(),
            values,
            current,
        })
    }

    pub fn cycle(&mut self) {
        let next = self
            .values
            .iter()
            .position(|v| Some(v) == self.current.as_ref())
            .map_or(0, |i| (i + 1) % self.values.len());
        self.current = Some(self.values[next].clone());
    }

    pub fn set_if_valid(&mut self, value: &Value) {
        if self.values.contains(value) {
            self.current = Some(value.clone());
        }
    }
}

fn is_scalar(value: &Value) -> bool {
    value.is_string() || value.is_number() || value.is_boolean()
}

fn collect_branch_values(node: &Node, out: &mut BTreeMap<String, Vec<Value>>) {
    match node {
        Node::Branch(branch) => {
            if let Expr::Slot { slot, path } = &branch.on
                && path.is_empty()
            {
                let entry = out.entry(slot.clone()).or_default();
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
                    collect_branch_values(child, out);
                }
            }
        }
        Node::Element(el) => {
            for child in &el.children {
                collect_branch_values(child, out);
            }
        }
        Node::Fragment(frag) => {
            for child in &frag.children {
                collect_branch_values(child, out);
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                collect_branch_values(child, out);
            }
        }
        Node::List(list) => {
            for child in &list.children {
                collect_branch_values(child, out);
            }
        }
        Node::Instance(inst) => {
            for child in &inst.children {
                collect_branch_values(child, out);
            }
        }
        Node::CreateElement(create) => {
            for child in &create.children {
                collect_branch_values(child, out);
            }
        }
        Node::RenderFunction(rf) => {
            for child in &rf.children {
                collect_branch_values(child, out);
            }
        }
        Node::Text(_) | Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}

fn eval_slot_expr(expr: &Value, bindings: &BTreeMap<String, Value>) -> Option<Value> {
    match expr.get("kind").and_then(Value::as_str)? {
        "literal" => expr.get("value").cloned(),
        "slot" => {
            if expr["path"].as_array().is_some_and(|p| !p.is_empty()) {
                return None;
            }
            bindings.get(expr["slot"].as_str()?).cloned()
        }
        "unary" => {
            let val = eval_slot_expr(expr.get("value")?, bindings)?;
            match expr.get("operator").and_then(Value::as_str)? {
                "!" => Some(Value::Bool(!value_truthy(&val))),
                _ => None,
            }
        }
        "binary" => {
            let left = eval_slot_expr(expr.get("left")?, bindings)?;
            let right = eval_slot_expr(expr.get("right")?, bindings)?;
            match expr.get("operator").and_then(Value::as_str)? {
                "===" => Some(Value::Bool(left == right)),
                "!==" => Some(Value::Bool(left != right)),
                _ => None,
            }
        }
        _ => None,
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
        return expected == value;
    }
    if let Some(expected) = when.get("truthy").and_then(Value::as_bool) {
        return value_truthy(value) == expected;
    }
    false
}

fn substitute_expr_slots(expr: &mut Value, bindings: &BTreeMap<String, Value>) {
    if expr.get("kind").and_then(Value::as_str) == Some("slot")
        && expr["path"].as_array().is_none_or(Vec::is_empty)
        && let Some(slot_id) = expr.get("slot").and_then(Value::as_str)
        && let Some(val) = bindings.get(slot_id)
        && is_scalar(val)
    {
        *expr = json!({"kind": "literal", "value": val});
        return;
    }
    if let Some(obj) = expr.as_object_mut() {
        for value in obj.values_mut() {
            substitute_expr_slots(value, bindings);
        }
    } else if let Some(arr) = expr.as_array_mut() {
        for item in arr {
            substitute_expr_slots(item, bindings);
        }
    }
}

// Deterministically substitute explicit scalar slot bindings in text parts, style
// conditions, and declared branches. Never evaluate arbitrary app code or guess
// missing defaults.
fn project_node(node: &mut Value, bindings: &BTreeMap<String, Value>) {
    if node["kind"] == "branch" {
        if let Some(val) = eval_slot_expr(&node["on"], bindings) {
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
            let id = node["id"].clone();
            let location = node["location"].clone();
            *node = json!({
                "kind": "fragment",
                "id": id,
                "children": matched,
                "location": location
            });
        } else {
            return;
        }
    }
    if node["kind"] == "text" {
        for part in node
            .get_mut("parts")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if part["kind"] == "slot"
                && part["path"].as_array().is_none_or(Vec::is_empty)
                && let Some(slot_id) = part["slot"].as_str()
                && let Some(value) = bindings.get(slot_id)
                && is_scalar(value)
            {
                *part = json!({"kind": "literal", "value": value});
            }
        }
    }
    if let Some(styles) = node.get_mut("style").and_then(Value::as_array_mut) {
        for decl in styles {
            if let Some(when) = decl.get_mut("when")
                && let Some(expr) = when.get_mut("expr")
            {
                substitute_expr_slots(expr, bindings);
            }
        }
    }
    for child in node
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        project_node(child, bindings);
    }
    if let Some(child) = node.get_mut("child") {
        project_node(child, bindings);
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
    pub name: String,
    pub route: String,
    pub source: String,
    pub states: Vec<DeclaredState>,
    pub active_state: usize,
    pub state_truncation: Option<SourceInputTruncation>,
    pub overlays: Vec<DeclaredOverlay>,
    pub active_overlay: Option<usize>,
    pub choices: Vec<Choice>,
    pub frame: Result<Rc<Frame>, String>,
    component: Value,
    slot_ids: BTreeSet<String>,
}

pub fn location(loc: &Value) -> Option<String> {
    Some(format!(
        "{}:{}:{}",
        loc["file"].as_str()?,
        loc["line"].as_u64()?,
        loc["column"].as_u64()?
    ))
}

impl Card {
    pub fn has_controls(&self) -> bool {
        !self.states.is_empty()
            || !self.overlays.is_empty()
            || !self.choices.is_empty()
            || self.state_truncation.is_some()
    }

    pub fn active_state_label(&self) -> Option<&str> {
        self.states.get(self.active_state).map(|s| s.label.as_str())
    }

    pub fn active_overlay_name(&self) -> Option<&str> {
        self.active_overlay
            .and_then(|i| self.overlays.get(i))
            .map(|o| o.name.as_str())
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

    fn effective_bindings(&self) -> BTreeMap<String, Value> {
        let mut bindings = BTreeMap::new();
        if let Some(state) = self.states.get(self.active_state) {
            for (k, v) in &state.slots {
                bindings.insert(k.clone(), v.clone());
            }
        }
        for choice in &self.choices {
            if let Some(val) = &choice.current {
                bindings.insert(choice.id.clone(), val.clone());
            }
        }
        bindings
    }

    pub(crate) fn model(&self, env: &RenderEnv) -> Value {
        let mut model = (*self.metadata).clone();
        let mut component = self.component.clone();
        let bindings = self.effective_bindings();
        project_node(&mut component["root"], &bindings);
        if let Some(ov_idx) = self.active_overlay
            && let Some(overlay) = self.overlays.get(ov_idx)
        {
            let mut overlay_root = overlay.component["root"].clone();
            project_node(&mut overlay_root, &bindings);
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
        let context = shared_paint_context(&model, &env).ok_or("Missing paint context")?;
        let report = analyze_model(&model, &env);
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

type ViewportSize = (u32, u32);

struct ViewportCard {
    metadata: Rc<Value>,
    component: Value,
}

#[derive(Default)]
pub struct Archive {
    active_viewport: Option<ViewportSize>,
    other_viewports: BTreeMap<ViewportSize, Vec<ViewportCard>>,
    pub cards: Vec<Card>,
    pub edges: Vec<(usize, usize)>,
    pub present_edges: Vec<(usize, usize)>,
    pub diff: Option<DiffReport>,
    pub comments: CommentList,
    pub source_inputs_truncation: Option<SourceInputTruncation>,
}

impl Archive {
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
        // The adapter layout and style APIs both resolve the first component.
        // Share document facts and project only the current screen into that position.
        let screens = std::mem::take(&mut model.screens);
        let components = std::mem::take(&mut model.components);
        let _edges = std::mem::take(&mut model.edges);
        let mut metadata = serde_json::to_value(&model).map_err(|e| e.to_string())?;
        for key in ["components", "screens", "edges"] {
            metadata[key] = json!([]);
        }
        let metadata = Rc::new(metadata);
        let components_by_id: BTreeMap<String, dui_core::source_model::Component> =
            components.into_iter().map(|c| (c.id.clone(), c)).collect();
        let mut cards = Vec::with_capacity(screens.len());
        for screen in &screens {
            let component = components_by_id
                .get(&screen.component)
                .ok_or("Missing screen component")?;
            let loc = &screen.location;
            let mut branch_vals = BTreeMap::new();
            collect_branch_values(&component.root, &mut branch_vals);
            let slot_ids = component.slots.iter().map(|s| s.id.clone()).collect();
            let choices = component
                .slots
                .iter()
                .filter_map(|slot| {
                    let vals = branch_vals.get(&slot.id).map_or(&[][..], Vec::as_slice);
                    Choice::new(slot, vals)
                })
                .collect();
            cards.push(Card {
                id: screen.id.clone(),
                metadata: metadata.clone(),
                name: screen.name.clone(),
                route: screen
                    .route
                    .clone()
                    .or_else(|| screen.route_template.clone())
                    .unwrap_or_else(|| screen.name.clone()),
                source: format!("{}:{}:{}", loc.file, loc.line, loc.column),
                states: vec![],
                active_state: 0,
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                choices,
                component: serde_json::to_value(component).map_err(|e| e.to_string())?,
                frame: Err("Awaiting layout".into()),
                slot_ids,
            });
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
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                frame: Err(message),
                component: Value::Null,
                metadata: Rc::default(),
                choices: vec![],
                slot_ids: BTreeSet::new(),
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
            if other.component["id"] != card.component["id"] || other.slot_ids != card.slot_ids {
                return Err(format!("Viewport component mismatch for {}", card.id));
            }
            models.push(ViewportCard {
                metadata: other.metadata,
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
}

//! Links a one-shot JSON fetch in an effect to the state it settles.

use super::{
    super::{
        symbols::Files,
        syntax::{File, children, unwrap_expr},
    },
    json_fetch::{direct_fetch_argument, fetched_argument, json_receiver},
    manifests::{fetched_expr, load_url, record_json_file},
    static_calls::{StaticValue, eval_static_value, static_json},
    syntax_queries::{
        descendant_of, enclosing_function, find_declarator, find_in, first_arg, is_react_hook,
        sole_argument, sole_parameter, unwrap_await, walk_all,
    },
};
use crate::syntax::field;
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tree_sitter::Node as Ast;

/// Link a one-shot local JSON fetch effect into the external state it settles.
///
/// This is deliberately narrower than executing effects: the callback must read a response
/// through the built-in JSON path, the URL must fold to one project file, and the setter may
/// receive either that JSON value or one unary call of a pure project function. The pure
/// function is already bounded by the shared pure-expression compiler; cancellation flags,
/// cleanup and dependency bookkeeping are not modeled. Anything outside that shape remains
/// unknown.
pub(super) fn link_static_json_effects(
    project: &Path,
    files: &Files,
    model: &mut m::SourceModel,
    html: &str,
) {
    let mut linked_files = Vec::new();
    for state in unsettled_states(files, model) {
        let Some(fetch) = effect_fetch(&state, files, html, model) else {
            continue;
        };
        let Some(asset) = load_url(project, &fetch.url) else {
            continue;
        };
        let Some(value) = settled_value(files, state.file, &fetch, fetched_expr(&asset)) else {
            continue;
        };
        let slot = &mut model.components[state.component].slots[state.slot];
        if slot.first_visit.is_none() {
            slot.first_visit = Some(value);
            linked_files.push((asset.path, asset.sha256));
        }
    }
    for (path, sha256) in linked_files {
        record_json_file(model, &path, &sha256);
    }
}

/// A `useState` pair behind a slot whose value is not known yet.
struct UnsettledState<'a> {
    component: usize,
    slot: usize,
    file: &'a File,
    component_id: String,
    state: String,
    setter: String,
}

fn unsettled_states<'a>(files: &'a Files, model: &m::SourceModel) -> Vec<UnsettledState<'a>> {
    let mut states = Vec::new();
    for (component_index, component) in model.components.iter().enumerate() {
        for (slot_index, slot) in component.slots.iter().enumerate() {
            let unknown = match slot.kind {
                m::SlotKind::External => slot.initial.is_none(),
                m::SlotKind::Local => {
                    matches!(slot.initial, Some(m::Expr::Literal { value: Value::Null }))
                }
                m::SlotKind::Prop
                | m::SlotKind::Store
                | m::SlotKind::Context
                | m::SlotKind::Route
                | m::SlotKind::Query => false,
            };
            if !unknown || slot.first_visit.is_some() {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some((state, setter)) = state_pair_for_slot(file, &slot.name) else {
                continue;
            };
            states.push(UnsettledState {
                component: component_index,
                slot: slot_index,
                file,
                component_id: component.id.clone(),
                state,
                setter,
            });
        }
    }
    states
}

/// The setter's argument with the fetched JSON in place of the variable that holds it.
fn settled_value(
    files: &Files,
    file: &File,
    fetch: &EffectFetch<'_>,
    json: m::Expr,
) -> Option<m::Expr> {
    let is_json = |node: Ast<'_>| node.kind() == "identifier" && file.text(node) == fetch.json;
    if is_json(fetch.argument) {
        return Some(json);
    }
    if fetch.argument.kind() != "call_expression" || !is_json(sole_argument(fetch.argument)?) {
        return None;
    }
    let callee = crate::pure::Compiler::new(files, None)
        .compile_render_expression(file, field(fetch.argument, "function")?)
        .filter(|callee| !crate::pure::has_opaque(callee))?;
    Some(m::Expr::Call {
        callee: Box::new(callee),
        arguments: vec![json],
    })
}

fn state_pair_for_slot(file: &File, state: &str) -> Option<(String, String)> {
    find_in(file.tree.root_node(), &mut |node| {
        let pattern = field(node, "name").filter(|name| name.kind() == "array_pattern")?;
        let value = field(node, "value").map(unwrap_expr)?;
        if node.kind() != "variable_declarator" || !is_react_hook(file, value, "useState") {
            return None;
        }
        let names: Vec<_> = children(pattern)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|child| file.text(child))
            .collect();
        match names[..] {
            [name, setter] if name == state => Some((name.to_owned(), setter.to_owned())),
            _ => None,
        }
    })
}

fn effect_callbacks<'a>(file: &File, root: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    walk_all(root, &mut |node| {
        if node.kind() == "call_expression"
            && is_react_hook(file, node, "useEffect")
            && let Some(callback) = first_arg(node).map(unwrap_expr)
            && matches!(callback.kind(), "arrow_function" | "function_expression")
        {
            out.push(callback);
        }
    });
    out
}

fn expression_roots(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let node = unwrap_expr(node);
    match node.kind() {
        "identifier" | "shorthand_property_identifier" => {
            out.insert(file.text(node).to_owned());
        }
        "member_expression" | "subscript_expression" => {
            if let Some(object) = field(node, "object") {
                expression_roots(file, object, out);
            }
        }
        "call_expression" => {
            if let Some(arguments) = field(node, "arguments") {
                for argument in children(arguments) {
                    expression_roots(file, argument, out);
                }
            }
        }
        _ => {
            for child in children(node) {
                expression_roots(file, child, out);
            }
        }
    }
}

fn collect_instances(value: &Value, target: &str, out: &mut Vec<Value>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("instance")
                && object.get("component").and_then(Value::as_str) == Some(target)
            {
                out.push(value.clone());
            }
            for child in object.values() {
                collect_instances(child, target, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_instances(child, target, out);
            }
        }
        _ => {}
    }
}

fn singleton_instance_prop(model: &m::SourceModel, component: &str, prop: &str) -> Option<m::Expr> {
    let encoded = serde_json::to_value(model).ok()?;
    let mut instances = Vec::new();
    collect_instances(&encoded, component, &mut instances);
    let [instance] = instances.as_slice() else {
        return None;
    };
    let expression = instance.get("props")?.get(prop)?.clone();
    serde_json::from_value(expression).ok()
}

fn model_expr_value(model: &m::SourceModel, expr: &m::Expr, depth: usize) -> Option<Value> {
    if depth > 16 {
        return None;
    }
    match expr {
        m::Expr::Literal { value } => Some(value.clone()),
        m::Expr::Undefined => None,
        m::Expr::Slot { slot, path } => {
            let slot = model
                .components
                .iter()
                .flat_map(|component| component.slots.iter())
                .find(|candidate| candidate.id == *slot)?;
            let mut value = model_expr_value(model, slot.initial.as_ref()?, depth + 1)?;
            for key in path {
                value = value.get(key)?.clone();
            }
            Some(value)
        }
        m::Expr::Object { properties } => {
            let mut out = serde_json::Map::new();
            for (key, value) in properties {
                out.insert(key.clone(), model_expr_value(model, value, depth + 1)?);
            }
            Some(Value::Object(out))
        }
        m::Expr::Binary {
            operator,
            left,
            right,
        } if operator == "===" || operator == "!==" => {
            let left = model_expr_value(model, left, depth + 1)?;
            let right = model_expr_value(model, right, depth + 1)?;
            Some(Value::Bool((left == right) == (operator == "===")))
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            let condition = model_expr_value(model, condition, depth + 1)?;
            let truthy = match condition {
                Value::Null => false,
                Value::Bool(value) => value,
                Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.),
                Value::String(value) => !value.is_empty(),
                Value::Array(_) | Value::Object(_) => true,
            };
            model_expr_value(
                model,
                if truthy { consequent } else { alternate },
                depth + 1,
            )
        }
        _ => None,
    }
}

fn singleton_prop_value(model: &m::SourceModel, component: &str, prop: &str) -> Option<Value> {
    let expression = singleton_instance_prop(model, component, prop)?;
    model_expr_value(model, &expression, 0)
}

fn setter_call_count(file: &File, root: Ast<'_>, setter: &str) -> usize {
    let mut count = 0;
    walk_all(root, &mut |node| {
        count += usize::from(is_call_of(file, node, setter))
    });
    count
}

/// `fetch(url).then((response) => response.json()).then((json) => setter(json))`.
fn promise_fetch<'a>(
    file: &'a File,
    callback: Ast<'a>,
    setter: &str,
) -> Option<FetchedArgument<'a>> {
    find_in(callback, &mut |node| {
        let (converted, settle) = then_callback(file, node)?;
        if setter_call_count(file, settle, setter) != 1 {
            return None;
        }
        let json = sole_parameter(file, settle)?;
        let argument = find_in(settle, &mut |call| {
            is_call_of(file, call, setter).then(|| sole_argument(call))?
        })?;
        let (response, convert) = then_callback(file, converted)?;
        if !file.text(convert).contains(".json") {
            return None;
        }
        Some(FetchedArgument {
            url: direct_fetch_argument(file, response)?,
            json,
            argument,
        })
    })
}

/// The receiver and the inline callback of a call of `then`.
fn then_callback<'a>(file: &File, node: Ast<'a>) -> Option<(Ast<'a>, Ast<'a>)> {
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "member_expression" || file.name(function, "property") != Some("then") {
        return None;
    }
    let callback = first_arg(node)
        .map(unwrap_expr)
        .filter(|callback| matches!(callback.kind(), "arrow_function" | "function_expression"))?;
    Some((unwrap_expr(field(function, "object")?), callback))
}

fn is_call_of(file: &File, node: Ast<'_>, name: &str) -> bool {
    node.kind() == "call_expression"
        && field(node, "function")
            .is_some_and(|function| function.kind() == "identifier" && file.text(function) == name)
}

/// What an effect passes to a state setter after it fetched JSON.
struct FetchedArgument<'a> {
    url: Ast<'a>,
    /// The variable that holds the decoded JSON.
    json: &'a str,
    argument: Ast<'a>,
}

struct EffectFetch<'a> {
    url: String,
    json: &'a str,
    argument: Ast<'a>,
}

/// The first effect that settles `state` from a URL that is known without running it, given the
/// one prop value the component is used with.
fn effect_fetch<'a>(
    state: &UnsettledState<'a>,
    files: &Files,
    html: &str,
    model: &m::SourceModel,
) -> Option<EffectFetch<'a>> {
    let file = state.file;
    let root = file.tree.root_node();
    let declarator = find_declarator(file, root, &state.state)?;
    let owner = enclosing_function(declarator).unwrap_or(root);
    effect_callbacks(file, owner)
        .into_iter()
        .filter(|callback| descendant_of(*callback, owner))
        .filter_map(|callback| {
            awaited_fetch(file, callback, &state.setter)
                .or_else(|| promise_fetch(file, callback, &state.setter))
        })
        .find_map(|fetched| {
            let known_url = |env: &BTreeMap<String, StaticValue>| {
                let url = eval_static_value(files, file, fetched.url, env, html, 0)?;
                if let StaticValue::Str(url) = url {
                    Some(url)
                } else {
                    None
                }
            };
            let url = known_url(&BTreeMap::new()).or_else(|| {
                let mut roots = BTreeSet::new();
                expression_roots(file, fetched.url, &mut roots);
                let prop = roots.pop_first().filter(|_| roots.is_empty())?;
                let value = singleton_prop_value(model, &state.component_id, &prop)?;
                known_url(&BTreeMap::from([(prop, static_json(&value))]))
            })?;
            Some(EffectFetch {
                url,
                json: fetched.json,
                argument: fetched.argument,
            })
        })
}

/// `const response = await fetch(url); const json = await response.json(); setter(json)`, where
/// the setter may also receive one call with `json` as its only argument.
fn awaited_fetch<'a>(
    file: &'a File,
    callback: Ast<'a>,
    setter: &str,
) -> Option<FetchedArgument<'a>> {
    find_in(callback, &mut |node| {
        if !is_call_of(file, node, setter) {
            return None;
        }
        let argument = sole_argument(node)?;
        let json = match argument.kind() {
            "identifier" => argument,
            "call_expression" => {
                sole_argument(argument).filter(|only| only.kind() == "identifier")?
            }
            _ => return None,
        };
        let json = file.text(json);
        let declared =
            |name: &str| field(find_declarator(file, callback, name)?, "value").map(unwrap_await);
        let response = json_receiver(file, declared(json)?)
            .filter(|response| response.kind() == "identifier")?;
        Some(FetchedArgument {
            url: fetched_argument(file, declared(file.text(response))?)?,
            json,
            argument,
        })
    })
}

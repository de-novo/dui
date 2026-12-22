//! Links a one-shot JSON fetch in an effect to the state it settles.

use super::{
    super::{
        symbols::Files,
        syntax::{File, children, unwrap_expr},
    },
    json_fetch::{direct_fetch_argument, fetched_argument, json_receiver},
    manifests::{Manifest, load_url, record_source_file},
    static_calls::{StaticValue, eval_static_value, static_json},
    syntax_queries::{
        descendant_of, enclosing_function, find_declarator, first_arg, is_react_hook,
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
    struct Target {
        component: usize,
        slot: usize,
        file: String,
        component_id: String,
        state: String,
        setter: String,
    }

    let mut targets = Vec::new();
    for (component_index, component) in model.components.iter().enumerate() {
        for (slot_index, slot) in component.slots.iter().enumerate() {
            if !matches!(slot.kind, m::SlotKind::External | m::SlotKind::Local)
                || slot.first_visit.is_some()
                || (slot.kind == m::SlotKind::External && slot.initial.is_some())
                || (slot.kind == m::SlotKind::Local
                    && !matches!(slot.initial, Some(m::Expr::Literal { value: Value::Null })))
            {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some((state, setter)) = state_pair_for_slot(file, &slot.name) else {
                continue;
            };
            targets.push(Target {
                component: component_index,
                slot: slot_index,
                file: file.path.clone(),
                component_id: component.id.clone(),
                state,
                setter,
            });
        }
    }

    let mut linked_files = Vec::new();
    for target in targets {
        let Some(file) = files.get(&target.file) else {
            continue;
        };
        let Some((url, raw, argument)) = static_effect_binding(
            file,
            &target.state,
            &target.setter,
            files,
            html,
            model,
            &target.component_id,
        ) else {
            continue;
        };
        let Some(asset) = load_url(project, &url) else {
            continue;
        };
        let json = if asset.bytes.len() <= 64 * 1024 {
            m::Expr::Literal {
                value: asset.value.clone(),
            }
        } else {
            m::Expr::StaticAsset {
                path: asset.path.clone(),
                sha256: asset.sha256.clone(),
            }
        };
        let value = if argument.kind() == "identifier" && file.text(argument) == raw {
            json
        } else if argument.kind() == "call_expression" {
            let args = children(field(argument, "arguments").unwrap_or(argument));
            let [only] = args.as_slice() else {
                continue;
            };
            let only = unwrap_expr(*only);
            if only.kind() != "identifier" || file.text(only) != raw {
                continue;
            }
            let Some(callee_node) = field(argument, "function") else {
                continue;
            };
            let mut compiler = crate::pure::Compiler::new(files, None);
            let Some(callee) = compiler.compile_render_expression(file, callee_node) else {
                continue;
            };
            if crate::pure::has_opaque(&callee) {
                continue;
            }
            m::Expr::Call {
                callee: Box::new(callee),
                arguments: vec![json],
            }
        } else {
            continue;
        };
        let slot = &mut model.components[target.component].slots[target.slot];
        if slot.first_visit.is_none() {
            slot.first_visit = Some(value);
            linked_files.push((target.file.clone(), asset.path, asset.sha256));
        }
    }
    for (referrer, path, sha256) in linked_files {
        record_source_file(
            model,
            &referrer,
            &Manifest {
                path,
                bytes: Vec::new(),
                value: Value::Null,
                sha256,
                imported: false,
                inline: false,
            },
        );
    }
}

fn state_pair_for_slot(file: &File, state: &str) -> Option<(String, String)> {
    let mut out = None;
    walk_all(file.tree.root_node(), &mut |node| {
        if out.is_some()
            || node.kind() != "variable_declarator"
            || field(node, "name").is_none_or(|name| name.kind() != "array_pattern")
            || field(node, "value")
                .map(unwrap_expr)
                .is_none_or(|value| !is_react_hook(file, value, "useState"))
        {
            return;
        }
        let names: Vec<_> = children(field(node, "name").unwrap_or(node))
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|child| file.text(child).to_owned())
            .collect();
        if names.len() == 2 && names[0] == state {
            out = Some((names[0].clone(), names[1].clone()));
        }
    });
    out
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
        if node.kind() == "call_expression"
            && field(node, "function").is_some_and(|function| {
                function.kind() == "identifier" && file.text(function) == setter
            })
        {
            count += 1;
        }
    });
    count
}

fn promise_effect_binding<'a>(
    file: &'a File,
    callback: Ast<'a>,
    setter: &str,
) -> Option<(Ast<'a>, String, Ast<'a>)> {
    let mut found = None;
    walk_all(callback, &mut |node| {
        if found.is_some() || node.kind() != "call_expression" {
            return;
        }
        let Some(function) = field(node, "function") else {
            return;
        };
        if function.kind() != "member_expression" || file.name(function, "property") != Some("then")
        {
            return;
        }
        let Some(settle_callback) = first_arg(node).map(unwrap_expr) else {
            return;
        };
        if !matches!(
            settle_callback.kind(),
            "arrow_function" | "function_expression"
        ) || setter_call_count(file, settle_callback, setter) != 1
        {
            return;
        }
        let Some(raw) = sole_parameter(file, settle_callback).map(str::to_owned) else {
            return;
        };
        let mut setter_argument = None;
        walk_all(settle_callback, &mut |inner| {
            if setter_argument.is_some() || inner.kind() != "call_expression" {
                return;
            }
            if field(inner, "function").is_some_and(|function| {
                function.kind() == "identifier" && file.text(function) == setter
            }) {
                setter_argument = sole_argument(inner);
            }
        });
        let Some(setter_argument) = setter_argument else {
            return;
        };
        let Some(first_then) = field(function, "object").map(unwrap_expr) else {
            return;
        };
        if first_then.kind() != "call_expression" {
            return;
        }
        let Some(first_function) = field(first_then, "function") else {
            return;
        };
        if first_function.kind() != "member_expression"
            || file.name(first_function, "property") != Some("then")
        {
            return;
        }
        let Some(json_callback) = first_arg(first_then).map(unwrap_expr) else {
            return;
        };
        if !matches!(
            json_callback.kind(),
            "arrow_function" | "function_expression"
        ) || !file.text(json_callback).contains(".json")
        {
            return;
        }
        let Some(fetch_call) = field(first_function, "object").map(unwrap_expr) else {
            return;
        };
        let Some(fetch_arg) = direct_fetch_argument(file, fetch_call) else {
            return;
        };
        found = Some((fetch_arg, raw, setter_argument));
    });
    found
}

fn static_effect_binding<'a>(
    file: &'a File,
    state: &str,
    setter: &str,
    files: &Files,
    html: &str,
    model: &m::SourceModel,
    component_id: &str,
) -> Option<(String, String, Ast<'a>)> {
    let state_decl = find_declarator(file, file.tree.root_node(), state)?;
    let owner = enclosing_function(state_decl).unwrap_or(file.tree.root_node());
    for callback in effect_callbacks(file, owner) {
        if !descendant_of(callback, owner) {
            continue;
        }
        let mut result = None;
        walk_all(callback, &mut |node| {
            if result.is_some() || node.kind() != "call_expression" {
                return;
            }
            let Some(function) = field(node, "function") else {
                return;
            };
            if function.kind() != "identifier" || file.text(function) != setter {
                return;
            }
            let Some(argument) = sole_argument(node) else {
                return;
            };
            let raw = if argument.kind() == "identifier" {
                file.text(argument).to_owned()
            } else if argument.kind() == "call_expression" {
                let args = children(field(argument, "arguments").unwrap_or(argument));
                let [only] = args.as_slice() else {
                    return;
                };
                let only = unwrap_expr(*only);
                if only.kind() != "identifier" {
                    return;
                }
                file.text(only).to_owned()
            } else {
                return;
            };
            let Some(raw_decl) = find_declarator(file, callback, &raw) else {
                return;
            };
            let Some(raw_value) = field(raw_decl, "value").map(unwrap_await) else {
                return;
            };
            let Some(receiver) = json_receiver(file, raw_value) else {
                return;
            };
            if receiver.kind() != "identifier" {
                return;
            }
            let Some(response_decl) = find_declarator(file, callback, file.text(receiver)) else {
                return;
            };
            let Some(fetch_arg) = field(response_decl, "value")
                .map(unwrap_await)
                .and_then(|response| fetched_argument(file, response))
            else {
                return;
            };
            result = Some((fetch_arg, raw, argument));
        });
        if result.is_none() {
            result = promise_effect_binding(file, callback, setter);
        }
        let Some((fetch_arg, raw, argument)) = result else {
            continue;
        };
        let env = BTreeMap::new();
        if let Some(StaticValue::Str(url)) =
            eval_static_value(files, file, fetch_arg, &env, html, 0)
        {
            return Some((url, raw, argument));
        }
        let mut roots = BTreeSet::new();
        expression_roots(file, fetch_arg, &mut roots);
        if roots.len() != 1 {
            continue;
        }
        let root = roots.into_iter().next()?;
        let Some(value) = singleton_prop_value(model, component_id, &root) else {
            continue;
        };
        let mut env = BTreeMap::new();
        env.insert(root, static_json(&value));
        if let Some(StaticValue::Str(url)) =
            eval_static_value(files, file, fetch_arg, &env, html, 0)
        {
            return Some((url, raw, argument));
        }
    }
    None
}

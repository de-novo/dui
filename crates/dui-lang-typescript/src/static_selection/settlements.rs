//! Works out which state a settled callback writes and what the slot then holds.

use super::{
    super::{
        symbols::{Files, literal, symbol},
        syntax::{File, children, unwrap_expr},
    },
    resource_effects::ResourceEffect,
    syntax_queries::{
        collect_kind, component_node, find_variable_declarator, function_decl, is_react_hook, nth,
        parameter_text, walk_shallow_calls,
    },
};
use crate::syntax::field;
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

#[derive(Clone)]
enum SetterWrite {
    Argument,
    Literal(Value),
}

type StateWrites = BTreeMap<String, m::Expr>;
type SettlementAssignments = BTreeMap<usize, (StateWrites, StateWrites)>;

pub(super) fn callback_state_updates(
    files: &Files,
    file: &File,
    component: &m::Component,
    callback: Ast<'_>,
    catalogs: &[crate::message_namespace::Catalog],
) -> Option<BTreeMap<String, m::Expr>> {
    let methods = record_methods(files, file, component).unwrap_or_default();
    let direct_setters = direct_state_setters(file, component);
    let mut calls = Vec::new();
    walk_shallow_calls(callback, &mut calls);
    if calls.len() > 8 {
        return None;
    }
    let mut updates = BTreeMap::new();
    for call in calls {
        let Some(callee) = field(call, "function") else {
            continue;
        };
        let argument = nth(field(call, "arguments").unwrap_or(call), 0);
        if callee.kind() == "identifier" {
            let Some(state) = direct_setters.get(file.text(callee)) else {
                continue;
            };
            let value = settled_argument(files, file, argument?, component, catalogs)?;
            updates.insert(state.clone(), value);
            continue;
        }
        if callee.kind() != "member_expression" {
            continue;
        }
        let Some(method) = file.name(callee, "property") else {
            continue;
        };
        let Some(object) = field(callee, "object") else {
            continue;
        };
        if object.kind() != "identifier"
            || !component.slots.iter().any(|slot| {
                slot.name == file.text(object)
                    && matches!(slot.initial, Some(m::Expr::Record { .. }))
            })
        {
            continue;
        }
        let Some(writes) = methods.get(method) else {
            continue;
        };
        for (field_name, write) in writes {
            let value = match write {
                SetterWrite::Literal(value) => m::Expr::Literal {
                    value: value.clone(),
                },
                SetterWrite::Argument => {
                    settled_argument(files, file, argument?, component, catalogs)?
                }
            };
            updates.insert(field_name.clone(), value);
        }
    }
    Some(updates)
}

fn direct_state_setters(file: &File, component: &m::Component) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(component_node) = component_node(file, component) else {
        return out;
    };
    let mut declarators = Vec::new();
    collect_kind(component_node, "variable_declarator", &mut declarators);
    for declarator in declarators {
        let Some(value) = field(declarator, "value").map(unwrap_expr) else {
            continue;
        };
        if value.kind() != "call_expression" || !is_react_hook(file, value, "useState") {
            continue;
        }
        let Some(pattern) = field(declarator, "name") else {
            continue;
        };
        if pattern.kind() != "array_pattern" {
            continue;
        }
        let entries = children(pattern);
        if entries.len() >= 2 {
            out.insert(
                file.text(entries[1]).to_owned(),
                file.text(entries[0]).to_owned(),
            );
        }
    }
    out
}

fn settled_argument(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    component: &m::Component,
    catalogs: &[crate::message_namespace::Catalog],
) -> Option<m::Expr> {
    let node = unwrap_expr(node);
    if let Some(value) = literal(file, node) {
        return Some(m::Expr::Literal { value });
    }
    for catalog in catalogs {
        if let Some(expr) = crate::message_namespace::lower_literal_message(
            Some(catalog),
            files,
            file,
            node,
            &component.slots,
        ) && !crate::pure::has_opaque(&expr)
        {
            return Some(expr);
        }
    }
    let names = component
        .slots
        .iter()
        .map(|slot| {
            (
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: Vec::new(),
                },
            )
        })
        .collect();
    let scope = crate::pure::HostScope {
        path: file.path.clone(),
        names,
    };
    crate::pure::Compiler::new(files, Some(scope)).compile_render_expression(file, node)
}

fn record_methods(
    files: &Files,
    file: &File,
    component: &m::Component,
) -> Option<BTreeMap<String, Vec<(String, SetterWrite)>>> {
    let slot = component
        .slots
        .iter()
        .find(|slot| matches!(slot.initial, Some(m::Expr::Record { .. })))?;
    let source = slot.source.as_deref()?;
    let hook_name = source.split('(').next()?.trim();
    let resolved = symbol(files, file, hook_name)?;
    let target = resolved.0;
    let hook = find_variable_declarator(target, target.tree.root_node(), resolved.1)
        .and_then(|decl| field(decl, "value"))
        .map(unwrap_expr)
        .filter(|node| matches!(node.kind(), "arrow_function" | "function"))
        .or_else(|| function_decl(target, resolved.1))?;
    let body = field(hook, "body").unwrap_or(hook);
    let mut states: BTreeMap<String, String> = BTreeMap::new();
    let mut declarators = Vec::new();
    collect_kind(body, "variable_declarator", &mut declarators);
    for decl in &declarators {
        let Some(value) = field(*decl, "value").map(unwrap_expr) else {
            continue;
        };
        if value.kind() != "call_expression"
            || field(value, "function").is_none_or(|function| target.text(function) != "useState")
        {
            continue;
        }
        let Some(pattern) = field(*decl, "name") else {
            continue;
        };
        if pattern.kind() != "array_pattern" {
            continue;
        }
        let entries = children(pattern);
        if entries.len() >= 2 {
            states.insert(
                target.text(entries[1]).to_owned(),
                target.text(entries[0]).to_owned(),
            );
        }
    }
    let mut returns = Vec::new();
    collect_kind(body, "return_statement", &mut returns);
    let record = returns.iter().rev().find_map(|statement| {
        nth(*statement, 0)
            .map(unwrap_expr)
            .filter(|node| node.kind() == "object")
    })?;
    let mut methods = BTreeMap::new();
    for property in children(record) {
        let (key, value) = match property.kind() {
            "shorthand_property_identifier" => (target.text(property).to_owned(), property),
            "pair" => {
                let Some(key) =
                    field(property, "key").and_then(|key| crate::render::object_key(target, key))
                else {
                    continue;
                };
                let Some(value) = field(property, "value") else {
                    continue;
                };
                (key, value)
            }
            _ => continue,
        };
        let value = unwrap_expr(value);
        if !matches!(value.kind(), "identifier" | "shorthand_property_identifier") {
            continue;
        }
        let name = target.text(value);
        if let Some(state) = states.get(name) {
            methods.insert(key, vec![(state.clone(), SetterWrite::Argument)]);
            continue;
        }
        let Some(decl) = declarators
            .iter()
            .find(|decl| target.name(**decl, "name") == Some(name))
        else {
            continue;
        };
        let Some(function) = field(*decl, "value")
            .map(unwrap_expr)
            .filter(|node| matches!(node.kind(), "arrow_function" | "function"))
        else {
            continue;
        };
        let parameter = children(field(function, "parameters").unwrap_or(function))
            .first()
            .and_then(|node| parameter_text(target, *node).map(str::to_owned));
        let mut writes = Vec::new();
        let mut valid = true;
        for statement in children(field(function, "body").unwrap_or(function)) {
            if statement.kind() != "expression_statement" {
                continue;
            }
            let Some(call) = nth(statement, 0).map(unwrap_expr) else {
                continue;
            };
            if call.kind() != "call_expression"
                || field(call, "function").is_none_or(|function| function.kind() != "identifier")
            {
                valid = false;
                break;
            }
            let setter = target.text(field(call, "function")?);
            let Some(state) = states.get(setter) else {
                valid = false;
                break;
            };
            let argument = nth(field(call, "arguments").unwrap_or(call), 0).map(unwrap_expr);
            let Some(argument) = argument else {
                valid = false;
                break;
            };
            if let Some(value) = literal(target, argument) {
                writes.push((state.clone(), SetterWrite::Literal(value)));
            } else if argument.kind() == "identifier"
                && Some(target.text(argument).to_owned()) == parameter
            {
                writes.push((state.clone(), SetterWrite::Argument));
            } else {
                valid = false;
                break;
            }
        }
        if valid && !writes.is_empty() {
            methods.insert(key, writes);
        }
    }
    Some(methods)
}

fn resource_outcome_expression(
    initial: m::Expr,
    first_visit: Option<m::Expr>,
    mount: m::Expr,
    effect: &ResourceEffect,
    failure: m::Expr,
    success: Option<m::Expr>,
) -> m::Expr {
    let base = first_visit.unwrap_or_else(|| initial.clone());
    let loaded = if effect.load_certain {
        success.unwrap_or_else(|| base.clone())
    } else {
        m::Expr::Opaque {
            text: "resource load continuation unproven".into(),
            reads: Vec::new(),
        }
    };
    let resource = m::Expr::Environment {
        fact: m::EnvironmentFact::ResourceAvailability,
        resource: Some(effect.resource.clone()),
    };
    let failed = m::Expr::Binary {
        operator: "===".into(),
        left: Box::new(resource),
        right: Box::new(m::Expr::Literal {
            value: Value::String("failed".into()),
        }),
    };
    let settled = m::Expr::Conditional {
        condition: Box::new(failed),
        consequent: Box::new(failure),
        alternate: Box::new(loaded),
    };
    m::Expr::Conditional {
        condition: Box::new(mount),
        consequent: Box::new(settled),
        alternate: Box::new(initial),
    }
}

pub(super) fn apply_resource_settlement(
    model: &mut m::SourceModel,
    owner_index: usize,
    effect: &ResourceEffect,
    mount: m::Expr,
    failure: BTreeMap<String, m::Expr>,
    success: BTreeMap<String, m::Expr>,
) {
    let component = &mut model.components[owner_index];
    let record_index = component
        .slots
        .iter()
        .position(|slot| matches!(slot.initial, Some(m::Expr::Record { .. })));
    let direct_names: BTreeSet<String> = component
        .slots
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != record_index)
        .map(|(_, slot)| slot.name.clone())
        .collect();
    let mut assignments: SettlementAssignments = BTreeMap::new();
    if let Some(index) = record_index {
        let record_failure = failure
            .iter()
            .filter(|(name, _)| !direct_names.contains(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let record_success = success
            .iter()
            .filter(|(name, _)| !direct_names.contains(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        assignments.insert(index, (record_failure, record_success));
    }
    for (index, slot) in component.slots.iter().enumerate() {
        if Some(index) == record_index {
            continue;
        }
        let direct_failure = failure
            .get(&slot.name)
            .map(|value| (slot.name.clone(), value.clone()));
        let direct_success = success
            .get(&slot.name)
            .map(|value| (slot.name.clone(), value.clone()));
        if direct_failure.is_some() || direct_success.is_some() {
            assignments.insert(
                index,
                (
                    direct_failure.into_iter().collect(),
                    direct_success.into_iter().collect(),
                ),
            );
        }
    }
    for (index, (failure, success)) in assignments {
        if failure.is_empty() && success.is_empty() {
            continue;
        }
        let slot = &mut component.slots[index];
        let Some(initial) = slot.initial.clone() else {
            continue;
        };
        let is_record = matches!(initial, m::Expr::Record { .. });
        let make_outcome = |writes: BTreeMap<String, m::Expr>, base: &m::Expr| {
            if is_record {
                m::Expr::Record {
                    base: Some(Box::new(base.clone())),
                    fields: writes,
                }
            } else {
                writes
                    .into_iter()
                    .next()
                    .map(|(_, value)| value)
                    .unwrap_or_else(|| base.clone())
            }
        };
        let base = slot.first_visit.clone().unwrap_or_else(|| initial.clone());
        let failure = make_outcome(failure, &base);
        let success = if success.is_empty() {
            None
        } else {
            Some(make_outcome(success, &base))
        };
        slot.first_visit = Some(resource_outcome_expression(
            initial,
            slot.first_visit.clone(),
            mount.clone(),
            effect,
            failure,
            success,
        ));
    }
}

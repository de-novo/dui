//! Finds effects that load an external resource and report how that ended.

use super::{
    super::{
        symbols::{Files, literal},
        syntax::{File, children, unwrap_expr},
    },
    resource_promises::resource_promise,
    syntax_queries::{
        component_node, find_variable_declarator, nth, parameter_text, scan_use_effects,
        walk_shallow_calls,
    },
};
use crate::syntax::field;
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

pub(super) struct ResourceEffect {
    pub(super) child: String,
    pub(super) resource: String,
    pub(super) failure_prop: Option<String>,
    pub(super) success_prop: Option<String>,
    pub(super) load_certain: bool,
}

pub(super) fn scan_resource_effects(
    files: &Files,
    component: &m::Component,
) -> Vec<ResourceEffect> {
    let Some(file) = files.get(&component.location.file) else {
        return Vec::new();
    };
    let Some(component_node) = component_node(file, component) else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    for (callback, dependencies) in scan_use_effects(file, component_node) {
        if !dependencies.is_some_and(|node| depends_only_on_props(file, component_node, node)) {
            continue;
        }
        let mut calls = Vec::new();
        walk_shallow_calls(unwrap_expr(callback), &mut calls);
        effects.extend(
            calls.into_iter().filter_map(|call| {
                resource_effect(files, file, component_node, &component.id, call)
            }),
        );
    }
    effects
}

/// A short dependency list of constants and props runs the effect once per mounted resource.
fn depends_only_on_props(file: &File, component: Ast<'_>, dependencies: Ast<'_>) -> bool {
    let dependencies = unwrap_expr(dependencies);
    if dependencies.kind() != "array" || children(dependencies).len() > 4 {
        return false;
    }
    let destructured = destructured_props(file, component);
    let is_prop =
        |node: Ast<'_>| node.kind() == "identifier" && destructured.contains(file.text(node));
    children(dependencies).into_iter().all(|dependency| {
        let dependency = unwrap_expr(dependency);
        literal(file, dependency).is_some()
            || is_prop(dependency)
            || (dependency.kind() == "member_expression"
                && field(dependency, "object")
                    .map(unwrap_expr)
                    .is_some_and(|object| {
                        is_prop(object)
                            || (object.kind() == "identifier"
                                && component_props_name(file, component) == Some(file.text(object)))
                    }))
    })
}

/// The effect of `load().then(..).catch(..)`, seen from its last `catch`.
fn resource_effect(
    files: &Files,
    file: &File,
    component: Ast<'_>,
    child: &str,
    terminal: Ast<'_>,
) -> Option<ResourceEffect> {
    let (load, handlers) = promise_chain(file, terminal)?;
    if !children(field(load, "arguments").unwrap_or(load)).is_empty() {
        return None;
    }
    let (resource, load_certain) =
        resource_promise(files, file, file.text(field(load, "function")?))?;
    let mut failure_prop = None;
    let mut success_prop = None;
    for (method, call) in handlers.into_iter().rev() {
        let Some(prop) = nth(field(call, "arguments").unwrap_or(call), 0)
            .map(unwrap_expr)
            .filter(|handler| matches!(handler.kind(), "arrow_function" | "function"))
            .and_then(|handler| continuation_callback_prop(file, component, handler))
        else {
            continue;
        };
        if method == "catch" {
            failure_prop = Some(prop);
        } else if success_prop.is_none() {
            success_prop = Some(prop);
        }
    }
    (failure_prop.is_some() || success_prop.is_some()).then(|| ResourceEffect {
        child: child.into(),
        resource,
        failure_prop,
        success_prop,
        load_certain,
    })
}

/// The call of a named function at the start of a chain that ends in `catch`, and the calls of
/// `then` and `catch` on it, last first.
fn promise_chain<'a>(
    file: &'a File,
    terminal: Ast<'a>,
) -> Option<(Ast<'a>, Vec<(&'a str, Ast<'a>)>)> {
    const MAX_HANDLERS: usize = 7;
    let mut handlers = Vec::new();
    let mut call = terminal;
    loop {
        if call.kind() != "call_expression" {
            return None;
        }
        let callee = field(call, "function")?;
        if callee.kind() == "identifier" {
            break;
        }
        if callee.kind() != "member_expression" {
            return None;
        }
        let method = file.name(callee, "property")?;
        if method != "catch" && (method != "then" || handlers.is_empty()) {
            return None;
        }
        handlers.push((method, call));
        call = unwrap_expr(field(callee, "object")?);
    }
    (1..=MAX_HANDLERS)
        .contains(&handlers.len())
        .then_some((call, handlers))
}

fn continuation_callback_prop(
    file: &File,
    component: Ast<'_>,
    callback: Ast<'_>,
) -> Option<String> {
    let mut calls = Vec::new();
    walk_shallow_calls(callback, &mut calls);
    let props_name = component_props_name(file, component);
    let destructured = destructured_props(file, component);
    let mut found = None;
    for call in calls {
        let Some(callee) = field(call, "function") else {
            continue;
        };
        let prop = if callee.kind() == "identifier" && destructured.contains(file.text(callee)) {
            Some(file.text(callee).to_owned())
        } else if callee.kind() == "member_expression" {
            let property = file.name(callee, "property")?.to_owned();
            let object = unwrap_expr(field(callee, "object")?);
            if (object.kind() == "identifier" && Some(file.text(object)) == props_name)
                || (object.kind() == "member_expression"
                    && file.name(object, "property") == Some("current")
                    && ref_exposes_prop(file, component, field(object, "object")?, &property))
            {
                Some(property)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(prop) = prop {
            if found.is_some() {
                return None;
            }
            found = Some(prop);
        }
    }
    found
}

fn component_props_name<'a>(file: &'a File, component: Ast<'a>) -> Option<&'a str> {
    let parameter = children(field(component, "parameters")?)
        .into_iter()
        .next()?;
    parameter_text(file, parameter).filter(|_| {
        children(field(component, "parameters").unwrap_or(component))
            .first()
            .is_some_and(|node| node.kind() != "object_pattern")
    })
}

fn destructured_props(file: &File, component: Ast<'_>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(parameters) = field(component, "parameters") else {
        return out;
    };
    let Some(parameter) = children(parameters).into_iter().next() else {
        return out;
    };
    let pattern = if parameter.kind() == "object_pattern" {
        Some(parameter)
    } else {
        field(parameter, "pattern")
    };
    let Some(pattern) = pattern else { return out };
    if pattern.kind() != "object_pattern" {
        return out;
    }
    for child in children(pattern) {
        match child.kind() {
            "shorthand_property_identifier_pattern" => {
                out.insert(file.text(child).to_owned());
            }
            "pair_pattern" => {
                if let Some(key) =
                    field(child, "key").and_then(|key| crate::render::object_key(file, key))
                {
                    out.insert(key);
                }
            }
            _ => {}
        }
    }
    out
}

fn ref_exposes_prop(file: &File, component: Ast<'_>, object: Ast<'_>, prop: &str) -> bool {
    if object.kind() != "identifier" {
        return false;
    }
    let Some(decl) = find_variable_declarator(file, component, file.text(object)) else {
        return false;
    };
    let Some(value) = field(decl, "value").map(unwrap_expr) else {
        return false;
    };
    if value.kind() != "call_expression"
        || field(value, "function").is_none_or(|function| file.text(function) != "useRef")
    {
        return false;
    }
    let Some(initial) = nth(field(value, "arguments").unwrap_or(value), 0).map(unwrap_expr) else {
        return false;
    };
    if initial.kind() != "object" {
        return false;
    }
    children(initial).into_iter().any(|pair| {
        pair.kind() == "pair"
            && field(pair, "key")
                .and_then(|key| crate::render::object_key(file, key))
                .as_deref()
                == Some(prop)
            && field(pair, "value").is_some_and(|value| {
                let value = unwrap_expr(value);
                value.kind() == "member_expression"
                    && file.name(value, "property") == Some(prop)
                    && field(value, "object").is_some_and(|object| object.kind() == "identifier")
            })
    })
}

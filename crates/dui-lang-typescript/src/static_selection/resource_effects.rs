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
    const MAX_CHAIN_LINKS: usize = 8;
    let mut out = Vec::new();
    let Some(file) = files.get(&component.location.file) else {
        return out;
    };
    let Some(component_node) = component_node(file, component) else {
        return out;
    };
    for (callback, deps) in scan_use_effects(file, component_node) {
        let Some(deps) = deps else { continue };
        let deps = unwrap_expr(deps);
        if deps.kind() != "array" || children(deps).len() > 4 {
            continue;
        }
        let destructured = destructured_props(file, component_node);
        let deps_static = children(deps).into_iter().all(|dep| {
            let dep = unwrap_expr(dep);
            literal(file, dep).is_some()
                || (dep.kind() == "identifier" && destructured.contains(file.text(dep)))
                || (dep.kind() == "member_expression"
                    && field(dep, "object").is_some_and(|object| {
                        let object = unwrap_expr(object);
                        object.kind() == "identifier"
                            && (destructured.contains(file.text(object))
                                || component_props_name(file, component_node)
                                    == Some(file.text(object)))
                    }))
        });
        if !deps_static {
            continue;
        }
        let mut calls = Vec::new();
        walk_shallow_calls(unwrap_expr(callback), &mut calls);
        for terminal in calls {
            if terminal.kind() != "call_expression" {
                continue;
            }
            let Some(callee) = field(terminal, "function") else {
                continue;
            };
            if callee.kind() != "member_expression"
                || file.name(callee, "property") != Some("catch")
            {
                continue;
            }
            let mut links = vec![("catch".to_owned(), terminal)];
            let mut base = field(callee, "object");
            while let Some(node) = base {
                let node = unwrap_expr(node);
                if node.kind() != "call_expression" {
                    break;
                }
                let Some(inner) = field(node, "function") else {
                    break;
                };
                if inner.kind() != "member_expression" {
                    if inner.kind() == "identifier" {
                        links.push(("base".to_owned(), node));
                    }
                    break;
                }
                let Some(method) = file.name(inner, "property") else {
                    break;
                };
                let method = method.to_owned();
                if method == "catch" || method == "then" {
                    links.push((method, node));
                } else {
                    links.clear();
                    break;
                }
                base = field(inner, "object");
            }
            if links.len() > MAX_CHAIN_LINKS {
                continue;
            }
            let Some((_, base_call)) = links.iter().find(|(kind, _)| kind == "base") else {
                continue;
            };
            if !children(field(*base_call, "arguments").unwrap_or(*base_call)).is_empty() {
                continue;
            }
            let Some(base_callee) = field(*base_call, "function") else {
                continue;
            };
            if base_callee.kind() != "identifier" {
                continue;
            }
            let Some((resource, load_certain)) =
                resource_promise(files, file, file.text(base_callee))
            else {
                continue;
            };
            let mut failure_prop = None;
            let mut success_prop = None;
            for (method, link) in links.iter().rev() {
                if method == "base" {
                    continue;
                }
                let Some(handler) = nth(field(*link, "arguments").unwrap_or(*link), 0) else {
                    continue;
                };
                let handler = unwrap_expr(handler);
                if !matches!(handler.kind(), "arrow_function" | "function") {
                    continue;
                }
                if let Some(prop) = continuation_callback_prop(file, component_node, handler) {
                    if method == "catch" {
                        failure_prop = Some(prop);
                    } else if success_prop.is_none() {
                        success_prop = Some(prop);
                    }
                }
            }
            if failure_prop.is_some() || success_prop.is_some() {
                out.push(ResourceEffect {
                    child: component.id.clone(),
                    resource,
                    failure_prop,
                    success_prop,
                    load_certain,
                });
            }
        }
    }
    out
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

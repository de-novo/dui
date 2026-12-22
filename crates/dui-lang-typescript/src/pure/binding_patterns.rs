//! Owns lowering parameters and destructuring to binding patterns.

use super::syntax_facts::object_key;
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub(super) fn binding_pattern(
    file: &File,
    node: Ast<'_>,
) -> Option<(m::BindingPattern, Vec<String>)> {
    if matches!(node.kind(), "required_parameter" | "optional_parameter")
        && let Some(default_node) = field(node, "value")
    {
        let pattern = field(node, "pattern").or_else(|| {
            children(node).into_iter().find(|child| {
                matches!(
                    child.kind(),
                    "identifier" | "object_pattern" | "array_pattern" | "rest_pattern"
                )
            })
        })?;
        let (inner, names) = binding_pattern(file, pattern)?;
        return Some((
            m::BindingPattern::Default {
                pattern: Box::new(inner),
                default: crate::render::static_literal(file, default_node),
            },
            names,
        ));
    }
    let mut pattern = node;
    if matches!(node.kind(), "required_parameter" | "optional_parameter") {
        pattern = field(node, "pattern").or_else(|| {
            children(node).into_iter().find(|child| {
                matches!(
                    child.kind(),
                    "identifier" | "object_pattern" | "array_pattern" | "rest_pattern"
                )
            })
        })?;
    }
    if node.kind() == "rest_parameter" || pattern.kind() == "rest_pattern" {
        let rest = if node.kind() == "rest_parameter" {
            node
        } else {
            pattern
        };
        let value = field(rest, "pattern")
            .or_else(|| first(rest))
            .map(unwrap_expr)?;
        if value.kind() != "identifier" {
            return None;
        }
        let name = file.text(value).to_owned();
        return Some((m::BindingPattern::Rest { name: name.clone() }, vec![name]));
    }
    if pattern.kind() == "assignment_pattern" {
        let left = field(pattern, "left")?;
        let right = field(pattern, "right")?;
        let (inner, names) = binding_pattern(file, left)?;
        return Some((
            m::BindingPattern::Default {
                pattern: Box::new(inner),
                default: crate::render::static_literal(file, right),
            },
            names,
        ));
    }
    if pattern.kind() == "identifier" {
        let name = file.text(pattern).to_owned();
        return Some((
            m::BindingPattern::Identifier { name: name.clone() },
            vec![name],
        ));
    }
    if pattern.kind() == "array_pattern" {
        let mut items = Vec::new();
        let mut rest = None;
        for child in children(pattern) {
            match child.kind() {
                "identifier" => items.push(file.text(child).to_owned()),
                "assignment_pattern" => {
                    let left = unwrap_expr(field(child, "left")?);
                    if left.kind() != "identifier" {
                        return None;
                    }
                    items.push(file.text(left).to_owned());
                }
                "rest_pattern" => {
                    let value = unwrap_expr(first(child)?);
                    if value.kind() != "identifier" {
                        return None;
                    }
                    rest = Some(file.text(value).to_owned());
                }
                _ => return None,
            }
        }
        let mut names = items.clone();
        if let Some(rest_name) = &rest {
            names.push(rest_name.clone());
        }
        return Some((m::BindingPattern::Array { items, rest }, names));
    }
    if pattern.kind() != "object_pattern" {
        return None;
    }
    let mut properties = BTreeMap::new();
    let mut names = Vec::new();
    let mut rest = None;
    let mut defaults = BTreeMap::new();
    let mut unsupported_defaults = BTreeSet::new();
    let mut default_value = |file: &File, key: &str, node: Ast<'_>| {
        if let Some(value) = crate::render::static_literal(file, node) {
            defaults.insert(key.to_owned(), value);
        } else {
            unsupported_defaults.insert(key.to_owned());
        }
    };
    for child in children(pattern) {
        match child.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(child).to_owned();
                properties.insert(name.clone(), name.clone());
                names.push(name);
            }
            "object_assignment_pattern" => {
                let left = field(child, "left")?;
                if left.kind() != "shorthand_property_identifier_pattern" {
                    return None;
                }
                let name = file.text(left).to_owned();
                properties.insert(name.clone(), name.clone());
                names.push(name.clone());
                default_value(file, &name, field(child, "right")?);
            }
            "pair_pattern" => {
                let key = object_key(file, field(child, "key")?)?;
                let value = field(child, "value")?;
                let (binding, default) = if value.kind() == "assignment_pattern" {
                    (field(value, "left")?, field(value, "right"))
                } else {
                    (value, None)
                };
                let binding = unwrap_expr(binding);
                if binding.kind() != "identifier" {
                    return None;
                }
                let name = file.text(binding).to_owned();
                properties.insert(key.clone(), name.clone());
                names.push(name);
                if let Some(default) = default {
                    default_value(file, &key, default);
                }
            }
            "rest_pattern" => {
                if rest.is_some() {
                    return None;
                }
                let value = unwrap_expr(first(child)?);
                if value.kind() != "identifier" {
                    return None;
                }
                let name = file.text(value).to_owned();
                rest = Some(name.clone());
                names.push(name);
            }
            _ => return None,
        }
    }
    Some((
        m::BindingPattern::Object {
            properties,
            rest,
            defaults,
            unsupported_defaults,
        },
        names,
    ))
}

pub(super) fn parameter_list(
    file: &File,
    function: Ast<'_>,
) -> Option<Vec<(m::BindingPattern, Vec<String>)>> {
    let nodes = if let Some(parameters) = field(function, "parameters") {
        children(parameters)
    } else if let Some(parameter) = field(function, "parameter") {
        vec![parameter]
    } else {
        vec![]
    };
    nodes
        .into_iter()
        .map(|node| binding_pattern(file, node))
        .collect()
}

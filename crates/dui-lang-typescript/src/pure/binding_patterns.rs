//! Owns lowering parameters and destructuring to binding patterns.

use crate::render::{object_key, static_literal};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

/// A pattern and the names it binds, in source order.
type Bound = (m::BindingPattern, Vec<String>);

fn identifier(file: &File, node: Ast<'_>) -> Option<String> {
    (node.kind() == "identifier").then(|| file.text(node).to_owned())
}

fn with_default(file: &File, pattern: Ast<'_>, default: Ast<'_>) -> Option<Bound> {
    let (pattern, names) = binding_pattern(file, pattern)?;
    Some((
        m::BindingPattern::Default {
            pattern: Box::new(pattern),
            default: static_literal(file, default),
        },
        names,
    ))
}

fn parameter_pattern(parameter: Ast<'_>) -> Option<Ast<'_>> {
    field(parameter, "pattern").or_else(|| {
        children(parameter).into_iter().find(|child| {
            matches!(
                child.kind(),
                "identifier" | "object_pattern" | "array_pattern" | "rest_pattern"
            )
        })
    })
}

pub(super) fn binding_pattern(file: &File, node: Ast<'_>) -> Option<Bound> {
    let pattern = match node.kind() {
        "required_parameter" | "optional_parameter" => {
            let pattern = parameter_pattern(node)?;
            if let Some(default) = field(node, "value") {
                return with_default(file, pattern, default);
            }
            pattern
        }
        _ => node,
    };
    match pattern.kind() {
        "rest_parameter" | "rest_pattern" => {
            let value = field(pattern, "pattern").or_else(|| first(pattern))?;
            let name = identifier(file, unwrap_expr(value))?;
            Some((m::BindingPattern::Rest { name: name.clone() }, vec![name]))
        }
        "assignment_pattern" => {
            with_default(file, field(pattern, "left")?, field(pattern, "right")?)
        }
        "identifier" => {
            let name = file.text(pattern).to_owned();
            Some((
                m::BindingPattern::Identifier { name: name.clone() },
                vec![name],
            ))
        }
        "array_pattern" => array_pattern(file, pattern),
        "object_pattern" => object_pattern(file, pattern),
        _ => None,
    }
}

fn array_pattern(file: &File, pattern: Ast<'_>) -> Option<Bound> {
    let mut items = Vec::new();
    let mut rest = None;
    for child in children(pattern) {
        match child.kind() {
            "identifier" => items.push(file.text(child).to_owned()),
            "assignment_pattern" => {
                items.push(identifier(file, unwrap_expr(field(child, "left")?))?);
            }
            "rest_pattern" => rest = Some(identifier(file, unwrap_expr(first(child)?))?),
            _ => return None,
        }
    }
    let names = items.iter().chain(&rest).cloned().collect();
    Some((m::BindingPattern::Array { items, rest }, names))
}

#[derive(Default)]
struct ObjectPattern {
    names: Vec<String>,
    properties: BTreeMap<String, String>,
    rest: Option<String>,
    defaults: BTreeMap<String, serde_json::Value>,
    unsupported_defaults: BTreeSet<String>,
}

impl ObjectPattern {
    fn bind(&mut self, file: &File, key: String, name: String, default: Option<Ast<'_>>) {
        if let Some(default) = default {
            if let Some(value) = static_literal(file, default) {
                self.defaults.insert(key.clone(), value);
            } else {
                self.unsupported_defaults.insert(key.clone());
            }
        }
        self.properties.insert(key, name.clone());
        self.names.push(name);
    }

    fn property(&mut self, file: &File, property: Ast<'_>) -> Option<()> {
        match property.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(property).to_owned();
                self.bind(file, name.clone(), name, None);
            }
            "object_assignment_pattern" => {
                let left = field(property, "left")?;
                if left.kind() != "shorthand_property_identifier_pattern" {
                    return None;
                }
                let name = file.text(left).to_owned();
                self.bind(file, name.clone(), name, Some(field(property, "right")?));
            }
            "pair_pattern" => {
                let key = object_key(file, field(property, "key")?)?;
                let value = field(property, "value")?;
                let (binding, default) = if value.kind() == "assignment_pattern" {
                    (field(value, "left")?, field(value, "right"))
                } else {
                    (value, None)
                };
                let name = identifier(file, unwrap_expr(binding))?;
                self.bind(file, key, name, default);
            }
            "rest_pattern" if self.rest.is_none() => {
                let name = identifier(file, unwrap_expr(first(property)?))?;
                self.names.push(name.clone());
                self.rest = Some(name);
            }
            _ => return None,
        }
        Some(())
    }
}

fn object_pattern(file: &File, pattern: Ast<'_>) -> Option<Bound> {
    let mut object = ObjectPattern::default();
    for property in children(pattern) {
        object.property(file, property)?;
    }
    Some((
        m::BindingPattern::Object {
            properties: object.properties,
            rest: object.rest,
            defaults: object.defaults,
            unsupported_defaults: object.unsupported_defaults,
        },
        object.names,
    ))
}

pub(super) fn parameter_list(file: &File, function: Ast<'_>) -> Option<Vec<Bound>> {
    let nodes = if let Some(parameters) = field(function, "parameters") {
        children(parameters)
    } else {
        field(function, "parameter").into_iter().collect()
    };
    nodes
        .into_iter()
        .map(|node| binding_pattern(file, node))
        .collect()
}

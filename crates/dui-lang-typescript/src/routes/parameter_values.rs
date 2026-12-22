//! Finds the values of a route parameter that select a component from a closed map.

use super::{
    expressions::{descendants, pair_key, unwrap_static},
    screens::Components,
};
use crate::syntax::{File, children, field};
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

/// Read a finite object map whose values are statically resolvable components. Dynamic
/// routes often select their error/status body through such a closed map keyed by the one
/// route parameter. Only maps with multiple component-valued entries are evidence; ordinary
/// one-entry config objects are not treated as route values.
pub(super) fn finite_parameter_values(
    file: &File,
    component: &str,
    parameter: &str,
    components: &Components<'_>,
) -> Vec<String> {
    let path = &file.path;
    let Some(body) = file
        .functions()
        .into_iter()
        .find(|(name, _)| format!("{path}#{name}") == component)
        .and_then(|(_, view)| field(view, "body"))
    else {
        return Vec::new();
    };
    let constants = constants(file, body);
    if !constants
        .iter()
        .any(|constant| reads_parameter(file, *constant, parameter))
    {
        return Vec::new();
    }
    let returned_tags = returned_tags(file, body);
    constants
        .iter()
        .filter(|constant| {
            file.name(**constant, "name")
                .is_some_and(|name| returned_tags.contains(name))
        })
        .filter_map(|constant| {
            let map_name = map_selected_by(file, field(*constant, "value")?, parameter)?;
            let map = constants
                .iter()
                .find(|constant| file.name(**constant, "name") == Some(map_name))
                .and_then(|constant| field(*constant, "value"))
                .map(unwrap_static)
                .filter(|value| value.kind() == "object")?;
            component_keys(file, map, components)
        })
        .find(|keys| keys.len() >= 2)
        .unwrap_or_default()
}

fn constants<'a>(file: &File, body: Ast<'a>) -> Vec<Ast<'a>> {
    children(body)
        .into_iter()
        .filter(|statement| {
            statement.kind() == "lexical_declaration" && file.text(*statement).starts_with("const ")
        })
        .flat_map(children)
        .filter(|n| n.kind() == "variable_declarator")
        .collect()
}

/// `const { parameter } = Route.useParams()`
fn reads_parameter(file: &File, constant: Ast<'_>, parameter: &str) -> bool {
    let takes_parameter = field(constant, "name")
        .filter(|pattern| pattern.kind() == "object_pattern")
        .is_some_and(|pattern| {
            children(pattern).into_iter().any(|key| {
                key.kind() == "shorthand_property_identifier_pattern" && file.text(key) == parameter
            })
        });
    takes_parameter
        && field(constant, "value")
            .filter(|value| value.kind() == "call_expression")
            .and_then(|call| field(call, "function"))
            .is_some_and(|callee| {
                callee.kind() == "member_expression"
                    && file.name(callee, "object") == Some("Route")
                    && file.name(callee, "property") == Some("useParams")
            })
}

fn returned_tags<'a>(file: &'a File, body: Ast<'a>) -> BTreeSet<&'a str> {
    children(body)
        .into_iter()
        .filter(|n| n.kind() == "return_statement")
        .flat_map(descendants)
        .filter(|n| matches!(n.kind(), "jsx_self_closing_element" | "jsx_opening_element"))
        .filter_map(|n| file.name(n, "name"))
        .collect()
}

/// The object in `map[parameter]`, which may be followed by a fallback.
fn map_selected_by<'a>(file: &'a File, value: Ast<'a>, parameter: &str) -> Option<&'a str> {
    let mut value = unwrap_static(value);
    if value.kind() == "binary_expression"
        && matches!(file.name(value, "operator"), Some("||" | "??"))
    {
        value = unwrap_static(field(value, "left")?);
    }
    if value.kind() != "subscript_expression" || file.name(value, "index") != Some(parameter) {
        return None;
    }
    file.name(value, "object")
}

/// The keys of a map, or `None` when an entry is not a component a route segment can select.
fn component_keys(file: &File, map: Ast<'_>, components: &Components<'_>) -> Option<Vec<String>> {
    children(map)
        .into_iter()
        .map(|pair| {
            let key = pair_key(file, pair)?;
            if key.is_empty() || key.contains(['/', '$', '*', '?', '#']) {
                return None;
            }
            let value = field(pair, "value").map(unwrap_static)?;
            if value.kind() != "identifier" {
                return None;
            }
            components.named(file, file.text(value))?;
            Some(key)
        })
        .collect()
}

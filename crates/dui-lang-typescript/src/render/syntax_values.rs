//! Reads names, attributes and object members from syntax.

use crate::syntax::{File, children, field, first, unwrap_expr};
use tree_sitter::Node as Ast;

pub(super) fn object_property<'a>(file: &File, object: Ast<'a>, wanted: &str) -> Option<Ast<'a>> {
    for child in children(object) {
        match child.kind() {
            "pair" => {
                if object_key(file, field(child, "key")?).as_deref() == Some(wanted)
                    && let Some(value) = field(child, "value")
                {
                    return Some(value);
                }
            }
            "shorthand_property_identifier" if file.text(child) == wanted => return Some(child),
            _ => {}
        }
    }
    None
}

pub(super) fn attr<'a>(f: &File, tag: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(tag)
        .into_iter()
        .filter(|n| n.kind() == "jsx_attribute")
        .find(|n| first(*n).is_some_and(|k| f.text(k) == key))
        .and_then(|n| children(n).get(1).copied())
}
pub(super) fn tag(n: Ast<'_>) -> Ast<'_> {
    field(n, "open_tag").unwrap_or(n)
}

pub(super) fn mentions_identifier(file: &File, node: Ast<'_>, name: &str) -> bool {
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
        && file.text(node) == name
    {
        return true;
    }
    children(node)
        .into_iter()
        .any(|child| mentions_identifier(file, child, name))
}

pub(super) fn pattern_binds_name(file: &File, node: Ast<'_>, name: &str) -> bool {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => file.text(node) == name,
        "member_expression" | "subscript_expression" | "property_identifier" => false,
        _ => children(node)
            .into_iter()
            .any(|child| pattern_binds_name(file, child, name)),
    }
}

pub(crate) fn object_key(file: &File, key: Ast<'_>) -> Option<String> {
    let raw = file.text(key);
    match key.kind() {
        "property_identifier" | "private_property_identifier" | "number" => Some(raw.into()),
        "string" => serde_json::from_str::<String>(raw).ok().or_else(|| {
            raw.strip_prefix('\'')
                .and_then(|v| v.strip_suffix('\''))
                .map(str::to_owned)
        }),
        _ => None,
    }
}
pub(super) fn object_pair<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    pair_entries(file, object)
        .into_iter()
        .find_map(|(name, value)| (name == key).then_some(value))
}

pub(super) fn pair_entries<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    children(object)
        .into_iter()
        .filter(|node| node.kind() == "pair")
        .filter_map(|node| {
            Some((
                object_key(file, field(node, "key")?)?,
                field(node, "value")?,
            ))
        })
        .collect()
}

pub(super) fn object_entries<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    children(object)
        .into_iter()
        .filter_map(|node| {
            if node.kind() == "pair" {
                Some((
                    object_key(file, field(node, "key")?)?,
                    field(node, "value")?,
                ))
            } else if node.kind() == "shorthand_property_identifier" {
                Some((file.text(node).to_owned(), node))
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn strip_type_assertion(mut n: Ast<'_>) -> Ast<'_> {
    while matches!(n.kind(), "as_expression" | "satisfies_expression") {
        let Some(child) = first(n) else { break };
        n = child;
    }
    n
}

// Restrict substitutions to a prior const in this exact statement block. Crossing
// a callback or another lexical scope could capture a shadowing parameter.
pub(crate) fn enclosing_const<'a>(file: &File, reference: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut ancestor = reference.parent()?;
    loop {
        match ancestor.kind() {
            "statement_block" => break,
            "arrow_function" | "function_expression" | "function_declaration" => return None,
            _ => ancestor = ancestor.parent()?,
        }
    }
    children(ancestor)
        .into_iter()
        .take_while(|statement| statement.end_byte() <= reference.start_byte())
        .filter(|statement| {
            statement.kind() == "lexical_declaration"
                && statement
                    .child(0)
                    .is_some_and(|token| token.kind() == "const")
        })
        .flat_map(children)
        .find(|declaration| file.name(*declaration, "name") == Some(name))
        .and_then(|declaration| field(declaration, "value"))
        .map(unwrap_expr)
}

pub(super) fn find_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|n| file.text(n) == name)
        {
            return Some(node);
        }
        pending.extend(children(node));
    }
    None
}

/// A simple positional parameter. Destructured parameters are rejected because substituting
/// them would require aliasing object and array patterns through control flow.
pub(super) fn parameter_binding(file: &File, node: Ast<'_>) -> Option<(String, bool, bool)> {
    if node.kind() == "identifier" {
        return Some((file.text(node).to_owned(), false, false));
    }
    if !matches!(
        node.kind(),
        "required_parameter" | "optional_parameter" | "rest_parameter"
    ) {
        return None;
    }
    let pattern = field(node, "pattern").or_else(|| {
        children(node).into_iter().find(|child| {
            matches!(
                child.kind(),
                "identifier" | "object_pattern" | "array_pattern"
            )
        })
    })?;
    if field(node, "value").is_some() {
        return None;
    }
    let rest = node.kind() == "rest_parameter" || pattern.kind() == "rest_pattern";
    let name = if pattern.kind() == "rest_pattern" {
        first(pattern).filter(|inner| inner.kind() == "identifier")?
    } else {
        pattern
    };
    (name.kind() == "identifier").then(|| {
        (
            file.text(name).to_owned(),
            rest,
            node.kind() == "optional_parameter",
        )
    })
}

//! Owns the comparisons a component makes with URL search parameters.

use super::{
    symbols::literal,
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

fn url_search_params_names(file: &File, body: Ast<'_>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(name), Some(value)) = (file.name(var, "name"), field(var, "value")) else {
            continue;
        };
        let value = unwrap_expr(value);
        if value.kind() == "new_expression"
            && field(value, "constructor")
                .is_some_and(|constructor| file.text(constructor) == "URLSearchParams")
        {
            out.insert(name.to_owned());
        }
    }
    out
}

fn url_query_get(file: &File, node: Ast<'_>, params: &BTreeSet<String>) -> Option<String> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "member_expression" || file.name(function, "property") != Some("get") {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" || !params.contains(file.text(object)) {
        return None;
    }
    literal(file, field(node, "arguments").and_then(first)?)?
        .as_str()
        .map(str::to_owned)
}

/// Initial URL query reads are inputs, not static answers. A `.get(key)` equality becomes a
/// boolean derivation over an explicit nullable query slot; interactions may later replace the
/// state, which is outside this initial model.
pub(crate) fn apply_url_query_comparisons(
    file: &File,
    body: Ast<'_>,
    id: &str,
    slots: &mut Vec<m::Slot>,
) {
    let params = url_search_params_names(file, body);
    if params.is_empty() {
        return;
    }
    let mut needed = BTreeSet::new();
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(name), Some(value)) = (file.name(var, "name"), field(var, "value")) else {
            continue;
        };
        let value = unwrap_expr(value);
        if value.kind() != "binary_expression"
            || !matches!(file.name(value, "operator"), Some("===" | "=="))
        {
            continue;
        }
        let left = field(value, "left").map(unwrap_expr);
        let right = field(value, "right").map(unwrap_expr);
        let mut pair = None;
        for (query_side, literal_side, flipped) in [(left, right, false), (right, left, true)] {
            let Some(query_side) = query_side else {
                continue;
            };
            let Some(param) = url_query_get(file, query_side, &params) else {
                continue;
            };
            let Some(expected) = literal_side.and_then(|node| literal(file, node)) else {
                continue;
            };
            pair = Some((param, expected, flipped));
            break;
        }
        let Some((param, expected, flipped)) = pair else {
            continue;
        };
        let query_name = format!("search.{param}");
        let query_id = format!("{id}.{query_name}");
        needed.insert((query_name, param));
        let query = m::Expr::Slot {
            slot: query_id,
            path: vec![],
        };
        let expected = m::Expr::Literal { value: expected };
        let (left, right) = if flipped {
            (expected, query)
        } else {
            (query, expected)
        };
        if let Some(slot) = slots.iter_mut().find(|slot| slot.name == name) {
            slot.initial = Some(m::Expr::Binary {
                operator: file.name(value, "operator").unwrap_or("===").into(),
                left: Box::new(left),
                right: Box::new(right),
            });
        }
    }
    for (query_name, param) in needed {
        if slots.iter().any(|slot| slot.name == query_name) {
            continue;
        }
        slots.insert(
            0,
            m::Slot {
                id: format!("{id}.{query_name}"),
                name: query_name,
                kind: m::SlotKind::Query,
                ty: m::TypeRef::String,
                optional: true,
                initial: Some(m::Expr::Literal { value: Value::Null }),
                first_visit: None,
                measurement: None,
                source: Some(param),
                origin: m::Origin::Syntax,
                location: file.loc(body),
            },
        );
    }
}

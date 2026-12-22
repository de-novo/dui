//! Owns the constant values visible inside a component.

use super::{
    mutation::mutated_locals,
    render,
    syntax::{File, children, field},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Immutable literal bindings visible to a straightforward component body. This is deliberately
/// narrower than JavaScript scope: only module constants and constants directly preceding the
/// component return participate, so nested shadowing cannot make an unrelated value look proven.
fn env_literal(file: &File, node: Ast<'_>, slots: &[m::Slot]) -> Option<Value> {
    let node = crate::syntax::unwrap_expr(node);
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    if node.kind() == "identifier" {
        return slots
            .iter()
            .find(|slot| slot.name == file.text(node))
            .and_then(|slot| slot.initial.as_ref())
            .and_then(|expr| match expr {
                m::Expr::Literal { value } => Some(value.clone()),
                _ => None,
            });
    }
    if node.kind() == "ternary_expression" {
        let condition = env_literal(file, crate::syntax::field(node, "condition")?, slots)?;
        let truthy = match condition {
            Value::Null => false,
            Value::Bool(value) => value,
            Value::Number(value) => value.as_f64().is_some_and(|v| v != 0.),
            Value::String(value) => !value.is_empty(),
            Value::Array(_) | Value::Object(_) => true,
        };
        return env_literal(
            file,
            crate::syntax::field(node, if truthy { "consequence" } else { "alternative" })?,
            slots,
        );
    }
    None
}

pub(crate) fn constant_env(
    file: &File,
    function: Ast<'_>,
    slots: &[m::Slot],
) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for node in children(file.tree.root_node()) {
        let declarators: Vec<_> = if node.kind() == "export_statement" {
            field(node, "declaration").into_iter().collect()
        } else {
            vec![node]
        };
        for declaration in declarators {
            if matches!(
                declaration.kind(),
                "lexical_declaration" | "variable_declaration"
            ) {
                for declarator in children(declaration) {
                    if file.text(declaration).trim_start().starts_with("const")
                        && let Some(name_node) =
                            field(declarator, "name").filter(|n| n.kind() == "identifier")
                        && let Some(value) = field(declarator, "value")
                            .and_then(|value| env_literal(file, value, slots))
                    {
                        out.insert(file.text(name_node).into(), value);
                    }
                }
            }
        }
    }
    if let Some(body) = field(function, "body").filter(|body| body.kind() == "statement_block") {
        let mutated = mutated_locals(file, body);
        for statement in children(body) {
            if statement.kind() == "return_statement" {
                break;
            }
            if matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            ) {
                for declarator in children(statement) {
                    if file.text(statement).trim_start().starts_with("const")
                        && let Some(name_node) =
                            field(declarator, "name").filter(|n| n.kind() == "identifier")
                        && !mutated.contains_key(file.text(name_node))
                        && let Some(value) = field(declarator, "value")
                            .and_then(|value| env_literal(file, value, slots))
                    {
                        out.insert(file.text(name_node).into(), value);
                    }
                }
            }
        }
    }
    out
}

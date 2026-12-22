//! Owns turning the initializer of a local into a model expression.

use super::{
    diagnostics::push_unique_diagnostics,
    pure, render,
    symbols::{Files, literal},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Lower a deterministic component-body derivation that uses only modeled slots. This is
/// intentionally narrower than JavaScript evaluation: no calls, mutation, arithmetic or effects.
pub(crate) fn derived_append_key(expr: m::Expr, key: String) -> m::Expr {
    match expr {
        m::Expr::Slot { slot, mut path } => {
            path.push(key);
            m::Expr::Slot { slot, path }
        }
        object => m::Expr::Index {
            object: Box::new(object),
            key: Box::new(m::Expr::Literal { value: key.into() }),
        },
    }
}

fn derived_chain(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    mut n: Ast<'_>,
    depth: usize,
) -> Option<m::Expr> {
    if depth >= 24 {
        return None;
    }
    enum Segment<'a> {
        Static(String, bool),
        Key(Ast<'a>, bool),
    }
    let mut segments = Vec::new();
    while matches!(n.kind(), "member_expression" | "subscript_expression") {
        if segments.len() >= 24 {
            return None;
        }
        let optional = field(n, "optional_chain").is_some();
        if n.kind() == "member_expression" {
            segments.push(Segment::Static(file.name(n, "property")?.into(), optional));
        } else {
            let index = field(n, "index")?;
            let static_key = literal(file, index).and_then(|value| match value {
                Value::String(value) => Some(value),
                Value::Number(value) => Some(value.to_string()),
                _ => None,
            });
            if let Some(key) = static_key.filter(|key| !key.is_empty()) {
                segments.push(Segment::Static(key, optional));
            } else {
                segments.push(Segment::Key(index, optional));
            }
        }
        n = field(n, "object")?;
    }
    if !matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
        return None;
    }
    segments.reverse();
    let name = file.text(n);
    let slot_name = if Some(name) == props_object {
        let Some(Segment::Static(first, _)) = segments.first() else {
            return None;
        };
        let first = first.clone();
        segments.drain(..1);
        first
    } else {
        name.into()
    };
    let slot = slots.iter().find(|slot| slot.name == slot_name)?;
    let mut expr = m::Expr::Slot {
        slot: slot.id.clone(),
        path: vec![],
    };
    for segment in segments {
        match segment {
            Segment::Static(key, true) => {
                expr = m::Expr::OptionalIndex {
                    object: Box::new(expr),
                    key: Box::new(m::Expr::Literal { value: key.into() }),
                }
            }
            Segment::Static(key, false) => expr = derived_append_key(expr, key),
            Segment::Key(node, optional) => {
                let key = derived_expr(file, slots, props_object, node, depth + 1)?;
                expr = if optional {
                    m::Expr::OptionalIndex {
                        object: Box::new(expr),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(expr),
                        key: Box::new(key),
                    }
                };
            }
        }
    }
    Some(expr)
}

fn literal_object_empty(expr: Option<&m::Expr>) -> bool {
    match expr {
        Some(m::Expr::Literal { value }) => {
            value.as_object().is_some_and(|object| object.is_empty())
        }
        Some(m::Expr::Object { properties }) => properties.is_empty(),
        _ => false,
    }
}

/// `Object.values({}).slice(...)` is the empty array for every slice argument list.
/// Only a source-proven empty object is used here: key order is observable for larger objects,
/// and JSON object storage is not evidence for JavaScript insertion order.
pub(crate) fn empty_object_values_slice(
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
) -> Option<m::Expr> {
    let n = unwrap_expr(node);
    if n.kind() != "call_expression" {
        return None;
    }
    let function = field(n, "function")?;
    if file.name(function, "property") != Some("slice") {
        return None;
    }
    let receiver = unwrap_expr(field(function, "object")?);
    if receiver.kind() != "call_expression" {
        return None;
    }
    let values = field(receiver, "function")?;
    if file.name(values, "property") != Some("values")
        || field(values, "object").is_none_or(|object| file.text(object) != "Object")
    {
        return None;
    }
    let argument = unwrap_expr(first(field(receiver, "arguments")?)?);
    let direct = match argument.kind() {
        "object" => children(argument).is_empty(),
        _ => false,
    };
    let through_slot = if matches!(
        argument.kind(),
        "identifier" | "shorthand_property_identifier"
    ) {
        slots
            .iter()
            .find(|slot| slot.name == file.text(argument))
            .is_some_and(|slot| literal_object_empty(slot.initial.as_ref()))
    } else {
        false
    };
    (direct || through_slot).then_some(m::Expr::Literal {
        value: serde_json::json!([]),
    })
}

pub(crate) fn pure_slot_expr(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Option<m::Expr> {
    let mut names = BTreeMap::new();
    for slot in slots {
        names.insert(
            slot.name.clone(),
            m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            },
        );
    }
    let mut compiler = pure::Compiler::new(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    let expr = if node.kind() == "call_expression" {
        compiler.compile_render_call(file, node)
    } else {
        compiler.compile_expression(file, node)
    };
    push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
    expr
}

pub(crate) fn derived_expr(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> Option<m::Expr> {
    if depth >= 24 {
        return None;
    }
    let n = unwrap_expr(node);
    if let Some(value) = render::static_literal(file, n) {
        return Some(m::Expr::Literal { value });
    }
    if let Some(value) = empty_object_values_slice(file, slots, n) {
        return Some(value);
    }
    for (suffix, path) in [
        (".getPageCount()", &["pageCount"][..]),
        (
            ".getState().pagination.pageIndex",
            &["state", "pagination", "pageIndex"][..],
        ),
    ] {
        if let Some(name) = file.text(n).strip_suffix(suffix)
            && let Some(slot) = slots.iter().find(|slot| slot.name == name)
        {
            return Some(m::Expr::Slot {
                slot: slot.id.clone(),
                path: path.iter().map(|key| (*key).into()).collect(),
            });
        }
    }
    // Tree-sitter records the `undefined` keyword as its own node, not an identifier.
    if n.kind() == "undefined"
        || (matches!(n.kind(), "identifier" | "shorthand_property_identifier")
            && file.text(n) == "undefined"
            && !slots.iter().any(|slot| slot.name == "undefined"))
    {
        return Some(m::Expr::Undefined);
    }
    if let Some(read) = derived_chain(file, slots, props_object, n, depth) {
        return Some(read);
    }
    if n.kind() == "ternary_expression" {
        return Some(m::Expr::Conditional {
            condition: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "condition")?,
                depth + 1,
            )?),
            consequent: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "consequence")?,
                depth + 1,
            )?),
            alternate: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "alternative")?,
                depth + 1,
            )?),
        });
    }
    if n.kind() == "unary_expression" && file.name(n, "operator") == Some("!") {
        let argument = field(n, "argument")?;
        return Some(m::Expr::Unary {
            operator: "!".into(),
            value: Box::new(derived_or_unresolved(
                file,
                slots,
                props_object,
                argument,
                depth + 1,
            )),
        });
    }
    if n.kind() == "binary_expression" {
        let operator = file.name(n, "operator")?;
        // Short-circuit operators stay ordered expressions when one operand is outside
        // the bounded derivation. Equality and arithmetic still require both operands.
        if matches!(operator, "&&" | "||" | "??") {
            let left = field(n, "left")?;
            let right = field(n, "right")?;
            return Some(m::Expr::Binary {
                operator: operator.into(),
                left: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    left,
                    depth + 1,
                )),
                right: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    right,
                    depth + 1,
                )),
            });
        }
        if matches!(
            operator,
            "+" | "===" | "!==" | "==" | "!=" | ">" | ">=" | "<" | "<="
        ) {
            return Some(m::Expr::Binary {
                operator: operator.into(),
                left: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    field(n, "left")?,
                    depth + 1,
                )),
                right: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    field(n, "right")?,
                    depth + 1,
                )),
            });
        }
    }
    None
}

/// Keep a versioned operand. A child past the depth bound, or one this pass cannot
/// represent, stays an unresolved opaque operand. Callers do not execute it.
fn derived_or_unresolved(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> m::Expr {
    derived_expr(file, slots, props_object, node, depth)
        .unwrap_or_else(|| unresolved_operand(file, slots, props_object, node, depth))
}

pub(crate) fn unresolved_operand(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> m::Expr {
    let node = unwrap_expr(node);
    let mut reads = Vec::new();
    // Continue from the caller's remaining budget. Restarting at 0 lets a child
    // already cut off at 24 re-enter derived_expr through this walk.
    collect_unresolved_reads(file, slots, props_object, node, &mut reads, depth);
    m::Expr::Opaque {
        text: file.text(node).into(),
        reads,
    }
}

pub(crate) fn collect_unresolved_reads(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    reads: &mut Vec<m::Expr>,
    depth: usize,
) {
    if depth >= 24 {
        return;
    }
    let n = unwrap_expr(node);
    if matches!(
        n.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        return;
    }
    // A derived operand already names its slot, item, and binding reads, including
    // optional indexes. Reuse that walk instead of matching expression kinds here.
    if let Some(expr) = derived_expr(file, slots, props_object, n, depth) {
        render::push_direct_reads(&expr, reads);
        return;
    }
    for child in children(n) {
        // `arguments` only groups a call's operand expressions. It is not an
        // expression, so charging it dropped an in-budget slot read.
        let next = if child.kind() == "arguments" {
            depth
        } else {
            depth + 1
        };
        collect_unresolved_reads(file, slots, props_object, child, reads, next);
    }
}

pub(crate) fn default_expr(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
) -> m::Expr {
    if let Some(value) = render::static_literal(file, node) {
        return m::Expr::Literal { value };
    }
    if let Some(expr) = derived_expr(file, slots, props_object, node, 0) {
        return expr;
    }
    m::Expr::Opaque {
        text: file.text(node).into(),
        reads: vec![],
    }
}

pub(crate) fn pure_zero_arg_initializer(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Option<m::Expr> {
    if !matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "identifier"
    ) || (!matches!(node.kind(), "identifier")
        && field(node, "parameters").is_none_or(|parameters| !children(parameters).is_empty()))
    {
        return None;
    }
    let names = slots
        .iter()
        .map(|slot| {
            (
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            )
        })
        .collect();
    let mut compiler = pure::Compiler::new(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    let function = compiler.compile_state_initializer_reference(file, node);
    push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
    let function = function?;
    Some(m::Expr::Call {
        callee: Box::new(function),
        arguments: vec![],
    })
}

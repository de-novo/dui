//! Owns turning the initializer of a local into a model expression.

use super::{
    diagnostics::push_unique_diagnostics,
    pure, render,
    symbols::{Files, literal},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use tree_sitter::Node as Ast;

const MAX_DEPTH: usize = 24;

/// The slots a component body reads by name.
#[derive(Clone, Copy)]
pub(crate) struct SlotReads<'a> {
    pub(crate) file: &'a File,
    pub(crate) slots: &'a [m::Slot],
    /// Name of the parameter that holds every prop, when the component does not destructure it.
    pub(crate) props_object: Option<&'a str>,
}

impl SlotReads<'_> {
    /// Lower a deterministic component-body derivation that uses only modeled slots. This is
    /// intentionally narrower than JavaScript evaluation: no calls, mutation, arithmetic or effects.
    pub(crate) fn derived(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let n = unwrap_expr(node);
        if let Some(value) = render::static_literal(self.file, n) {
            return Some(m::Expr::Literal { value });
        }
        if let Some(value) = self
            .empty_object_values_slice(n)
            .or_else(|| self.table_read(n))
        {
            return Some(value);
        }
        if self.is_undefined(n) {
            return Some(m::Expr::Undefined);
        }
        if let Some(read) = self.chain(n, depth) {
            return Some(read);
        }
        match n.kind() {
            "ternary_expression" => Some(m::Expr::Conditional {
                condition: Box::new(self.derived(field(n, "condition")?, depth + 1)?),
                consequent: Box::new(self.derived(field(n, "consequence")?, depth + 1)?),
                alternate: Box::new(self.derived(field(n, "alternative")?, depth + 1)?),
            }),
            "unary_expression" if self.file.name(n, "operator") == Some("!") => {
                Some(m::Expr::Unary {
                    operator: "!".into(),
                    value: Box::new(self.derived_or_unresolved(field(n, "argument")?, depth + 1)),
                })
            }
            // An operand outside the bounded derivation stays unresolved inside the expression.
            "binary_expression" => {
                let operator = self.file.name(n, "operator").filter(|operator| {
                    matches!(
                        *operator,
                        "&&" | "||"
                            | "??"
                            | "+"
                            | "==="
                            | "!=="
                            | "=="
                            | "!="
                            | ">"
                            | ">="
                            | "<"
                            | "<="
                    )
                })?;
                let (left, right) = (field(n, "left")?, field(n, "right")?);
                Some(m::Expr::Binary {
                    operator: operator.into(),
                    left: Box::new(self.derived_or_unresolved(left, depth + 1)),
                    right: Box::new(self.derived_or_unresolved(right, depth + 1)),
                })
            }
            _ => None,
        }
    }

    /// Reads of a table instance that name one field of its state.
    fn table_read(&self, n: Ast<'_>) -> Option<m::Expr> {
        let text = self.file.text(n);
        [
            (".getPageCount()", &["pageCount"][..]),
            (
                ".getState().pagination.pageIndex",
                &["state", "pagination", "pageIndex"][..],
            ),
        ]
        .into_iter()
        .find_map(|(suffix, path)| {
            let name = text.strip_suffix(suffix)?;
            let slot = self.slots.iter().find(|slot| slot.name == name)?;
            Some(m::Expr::Slot {
                slot: slot.id.clone(),
                path: path.iter().map(|key| (*key).into()).collect(),
            })
        })
    }

    /// Tree-sitter records the `undefined` keyword as its own node, not an identifier.
    fn is_undefined(&self, n: Ast<'_>) -> bool {
        n.kind() == "undefined"
            || (matches!(n.kind(), "identifier" | "shorthand_property_identifier")
                && self.file.text(n) == "undefined"
                && !self.slots.iter().any(|slot| slot.name == "undefined"))
    }

    fn chain(&self, mut n: Ast<'_>, depth: usize) -> Option<m::Expr> {
        enum Segment<'a> {
            Static(String, bool),
            Key(Ast<'a>, bool),
        }
        let mut segments = Vec::new();
        while matches!(n.kind(), "member_expression" | "subscript_expression") {
            if segments.len() >= MAX_DEPTH {
                return None;
            }
            let optional = field(n, "optional_chain").is_some();
            if n.kind() == "member_expression" {
                segments.push(Segment::Static(
                    self.file.name(n, "property")?.into(),
                    optional,
                ));
            } else {
                let index = field(n, "index")?;
                let static_key = literal(self.file, index).and_then(|value| match value {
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
        let name = self.file.text(n);
        let slot_name = if Some(name) == self.props_object {
            let Some(Segment::Static(first, _)) = segments.first() else {
                return None;
            };
            let first = first.clone();
            segments.drain(..1);
            first
        } else {
            name.into()
        };
        let slot = self.slots.iter().find(|slot| slot.name == slot_name)?;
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
                    let key = self.derived(node, depth + 1)?;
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

    /// `Object.values({}).slice(...)` is the empty array for every slice argument list.
    /// Only a source-proven empty object is used here: key order is observable for larger objects,
    /// and JSON object storage is not evidence for JavaScript insertion order.
    pub(crate) fn empty_object_values_slice(&self, node: Ast<'_>) -> Option<m::Expr> {
        let n = unwrap_expr(node);
        if n.kind() != "call_expression" {
            return None;
        }
        let function = field(n, "function")?;
        if self.file.name(function, "property") != Some("slice") {
            return None;
        }
        let receiver = unwrap_expr(field(function, "object")?);
        if receiver.kind() != "call_expression" {
            return None;
        }
        let values = field(receiver, "function")?;
        if self.file.name(values, "property") != Some("values")
            || field(values, "object").is_none_or(|object| self.file.text(object) != "Object")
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
            self.slots
                .iter()
                .find(|slot| slot.name == self.file.text(argument))
                .is_some_and(|slot| literal_object_empty(slot.initial.as_ref()))
        } else {
            false
        };
        (direct || through_slot).then_some(m::Expr::Literal {
            value: serde_json::json!([]),
        })
    }

    /// Keep a versioned operand. A child past the depth bound, or one this pass cannot
    /// represent, stays an unresolved opaque operand. Callers do not execute it.
    pub(crate) fn derived_or_unresolved(&self, node: Ast<'_>, depth: usize) -> m::Expr {
        self.derived(node, depth)
            .unwrap_or_else(|| self.unresolved(node, depth))
    }

    fn unresolved(&self, node: Ast<'_>, depth: usize) -> m::Expr {
        let node = unwrap_expr(node);
        let mut reads = Vec::new();
        // Continue from the caller's remaining budget. Restarting at 0 lets a child
        // already cut off at the bound re-enter the derivation through this walk.
        self.collect_unresolved_reads(node, &mut reads, depth);
        m::Expr::Opaque {
            text: self.file.text(node).into(),
            reads,
        }
    }

    pub(crate) fn collect_unresolved_reads(
        &self,
        node: Ast<'_>,
        reads: &mut Vec<m::Expr>,
        depth: usize,
    ) {
        if depth >= MAX_DEPTH {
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
        if let Some(expr) = self.derived(n, depth) {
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
            self.collect_unresolved_reads(child, reads, next);
        }
    }

    /// The value a parameter default or destructuring default gives.
    pub(crate) fn default_value(&self, node: Ast<'_>) -> m::Expr {
        self.derived(node, 0).unwrap_or_else(|| m::Expr::Opaque {
            text: self.file.text(node).into(),
            reads: vec![],
        })
    }

    /// The expression the bounded pure compiler proves for `node`.
    pub(crate) fn pure(
        &self,
        files: &Files,
        node: Ast<'_>,
        diagnostics: &mut Vec<m::Diagnostic>,
    ) -> Option<m::Expr> {
        let mut compiler = pure::Compiler::new(files, Some(self.host_scope()));
        let expr = if node.kind() == "call_expression" {
            compiler.compile_render_call(self.file, node)
        } else {
            compiler.compile_expression(self.file, node)
        };
        push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
        expr
    }

    /// The value a state initializer without parameters returns.
    pub(crate) fn pure_initializer(
        &self,
        files: &Files,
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
        let mut compiler = pure::Compiler::new(files, Some(self.host_scope()));
        let function = compiler.compile_state_initializer_reference(self.file, node);
        push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
        let function = function?;
        Some(m::Expr::Call {
            callee: Box::new(function),
            arguments: vec![],
        })
    }

    /// The component body as the pure compiler sees it: every slot under its name.
    pub(crate) fn host_scope(&self) -> pure::HostScope {
        pure::HostScope {
            path: self.file.path.clone(),
            names: self
                .slots
                .iter()
                .map(|slot| {
                    let read = m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: vec![],
                    };
                    (slot.name.clone(), read)
                })
                .collect(),
        }
    }
}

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

fn literal_object_empty(expr: Option<&m::Expr>) -> bool {
    match expr {
        Some(m::Expr::Literal { value }) => {
            value.as_object().is_some_and(|object| object.is_empty())
        }
        Some(m::Expr::Object { properties }) => properties.is_empty(),
        _ => false,
    }
}

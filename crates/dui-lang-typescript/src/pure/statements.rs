//! Owns lowering a function body without loops to one nested expression.

use super::{
    Compiler, MAX_DEPTH, MAX_STATEMENTS,
    lexical::{Lexical, lexical_after_value},
    opacity::{has_opaque, is_opaque},
    react_api::react_hook_call,
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) struct ConstBinding<'n> {
    name: String,
    value: Option<Ast<'n>>,
    state_initial: bool,
}

fn opaque_statements(file: &File, statements: &[Ast<'_>]) -> m::Expr {
    m::Expr::Opaque {
        text: statements
            .iter()
            .map(|statement| file.text(*statement))
            .collect::<Vec<_>>()
            .join("\n"),
        reads: vec![],
    }
}

impl<'a> Compiler<'a> {
    fn const_chain(
        &mut self,
        file: &File,
        bindings: &[ConstBinding<'_>],
        tail: &[Ast<'_>],
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let Some(binding) = bindings.first() else {
            return self.statements_expression(
                file,
                tail.to_vec(),
                lexical,
                host_active,
                depth + 1,
            );
        };
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let value = if binding.state_initial {
            binding
                .value
                .and_then(|call| field(call, "arguments"))
                .and_then(first)
                .map_or(m::Expr::Undefined, |initial| {
                    self.expression(file, initial, lexical, host_active, depth + 1)
                })
        } else {
            binding.value.map_or(m::Expr::Undefined, |value| {
                self.expression(file, value, lexical, host_active, depth + 1)
            })
        };
        let inner = binding.value.map_or_else(
            || lexical.with(&binding.name),
            |value| lexical_after_value(file, lexical, &binding.name, value),
        );
        let rest = self.const_chain(file, &bindings[1..], tail, &inner, host_active, depth + 1)?;
        Some(m::Expr::Call {
            callee: Box::new(m::Expr::Function {
                parameters: vec![m::BindingPattern::Identifier {
                    name: binding.name.clone(),
                }],
                body: Box::new(rest),
            }),
            arguments: vec![value],
        })
    }

    pub(super) fn statements_expression(
        &mut self,
        file: &File,
        statements: Vec<Ast<'_>>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH
            || statements.len() > MAX_STATEMENTS
            || statements.is_empty()
            || !self.spend()
        {
            return None;
        }
        let statement = statements[0];
        let tail = &statements[1..];
        match statement.kind() {
            "return_statement" => Some(first(statement).map_or(m::Expr::Undefined, |value| {
                self.expression(file, value, lexical, host_active, depth + 1)
            })),
            "lexical_declaration" | "variable_declaration"
                if statement
                    .child(0)
                    .is_some_and(|token| matches!(file.text(token), "const" | "let")) =>
            {
                let mut bindings = Vec::new();
                for declarator in children(statement) {
                    if declarator.kind() != "variable_declarator" {
                        return None;
                    }
                    let name = field(declarator, "name")?;
                    let value = field(declarator, "value").map(unwrap_expr);
                    if name.kind() == "identifier" {
                        bindings.push(ConstBinding {
                            name: file.text(name).to_owned(),
                            value,
                            state_initial: false,
                        });
                        continue;
                    }
                    if self.first_visit_hooks
                        && name.kind() == "array_pattern"
                        && value.is_some_and(|value| react_hook_call(file, value, &["useState"]))
                    {
                        let state = children(name)
                            .into_iter()
                            .find(|child| child.kind() == "identifier")?;
                        bindings.push(ConstBinding {
                            name: file.text(state).to_owned(),
                            value,
                            state_initial: true,
                        });
                        continue;
                    }
                    return None;
                }
                self.const_chain(file, &bindings, tail, lexical, host_active, depth + 1)
            }
            "expression_statement" => {
                let expression = first(statement).map(unwrap_expr)?;
                if self.first_visit_hooks
                    && react_hook_call(file, expression, &["useEffect", "useLayoutEffect"])
                {
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                if expression.kind() == "call_expression"
                    && let Some(function) = field(expression, "function")
                    && function.kind() == "member_expression"
                    && file.name(function, "property") == Some("add")
                    && let Some(object) = field(function, "object").map(unwrap_expr)
                    && object.kind() == "identifier"
                    && let Some(arguments) = field(expression, "arguments")
                    && children(arguments).len() == 1
                {
                    let name = file.text(object);
                    if !lexical.contains(name) || lexical.captured.contains(name) {
                        return None;
                    }
                    let argument = self.expression(
                        file,
                        children(arguments)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let value = m::Expr::Builtin {
                        name: "setAdd".into(),
                        arguments: vec![
                            m::Expr::Binding {
                                name: name.into(),
                                path: vec![],
                            },
                            argument,
                        ],
                    };
                    let inner = lexical.with(name);
                    let rest = self.statements_expression(
                        file,
                        tail.to_vec(),
                        &inner,
                        host_active,
                        depth + 1,
                    )?;
                    return Some(m::Expr::Call {
                        callee: Box::new(m::Expr::Function {
                            parameters: vec![m::BindingPattern::Identifier { name: name.into() }],
                            body: Box::new(rest),
                        }),
                        arguments: vec![value],
                    });
                }
                if expression.kind() != "assignment_expression" {
                    // A pure expression statement still has to be evaluated before control
                    // reaches the next statement, but its unused value cannot affect the
                    // render result. Keep host/unknown expressions rejected via has_opaque.
                    let value = self.expression(file, expression, lexical, host_active, depth + 1);
                    if has_opaque(&value) {
                        return None;
                    }
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                let left = unwrap_expr(field(expression, "left")?);
                // React's displayName is debugging metadata and does not participate in
                // rendering. If its value itself is pure, the assignment can be skipped
                // without changing the modeled render result; other member writes stay unsupported.
                if left.kind() == "member_expression"
                    && file.name(left, "property") == Some("displayName")
                {
                    let value = self.expression(
                        file,
                        field(expression, "right")?,
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    if has_opaque(&value) {
                        return None;
                    }
                    return self.statements_expression(
                        file,
                        tail.to_vec(),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                }
                if left.kind() != "identifier" {
                    return None;
                }
                let name = file.text(left);
                if !lexical.contains(name) || lexical.captured.contains(name) {
                    return None;
                }
                let right = field(expression, "right")?;
                let value = self.expression(file, right, lexical, host_active, depth + 1);
                let inner = lexical_after_value(file, lexical, name, right);
                let rest = self.statements_expression(
                    file,
                    tail.to_vec(),
                    &inner,
                    host_active,
                    depth + 1,
                )?;
                Some(m::Expr::Call {
                    callee: Box::new(m::Expr::Function {
                        parameters: vec![m::BindingPattern::Identifier { name: name.into() }],
                        body: Box::new(rest),
                    }),
                    arguments: vec![value],
                })
            }
            "if_statement" => {
                let condition = self.expression(
                    file,
                    field(statement, "condition")?,
                    lexical,
                    host_active,
                    depth + 1,
                );
                fn block<'n>(statement: Ast<'n>) -> Vec<Ast<'n>> {
                    if statement.kind() == "statement_block" {
                        children(statement)
                    } else {
                        vec![statement]
                    }
                }
                let mut yes = block(field(statement, "consequence")?);
                yes.extend(tail.iter().copied());
                let consequent = self
                    .statements_expression(file, yes.clone(), lexical, host_active, depth + 1)
                    .unwrap_or_else(|| opaque_statements(file, &yes));
                let mut no = field(statement, "alternative")
                    .and_then(|else_clause| first(else_clause))
                    .map(block)
                    .unwrap_or_default();
                no.extend(tail.iter().copied());
                if no.is_empty() {
                    return None;
                }
                let alternate = self
                    .statements_expression(file, no.clone(), lexical, host_active, depth + 1)
                    .unwrap_or_else(|| opaque_statements(file, &no));
                Some(m::Expr::Conditional {
                    condition: Box::new(condition),
                    consequent: Box::new(consequent),
                    alternate: Box::new(alternate),
                })
            }
            "switch_statement" if tail.is_empty() => {
                let discriminant_node = field(statement, "value").map(unwrap_expr)?;
                let discriminant =
                    self.expression(file, discriminant_node, lexical, host_active, depth + 1);
                let mut cases = Vec::new();
                let mut default = None;
                for clause in children(field(statement, "body")?) {
                    let (nodes, is_default) = match clause.kind() {
                        "switch_case" => (children(clause).get(1..)?.to_vec(), false),
                        "switch_default" => (children(clause), true),
                        _ => return None,
                    };
                    if nodes
                        .last()
                        .is_none_or(|last| last.kind() != "return_statement")
                    {
                        return None;
                    }
                    let value =
                        self.statements_expression(file, nodes, lexical, host_active, depth + 1)?;
                    if is_default {
                        if default.is_some() {
                            return None;
                        }
                        default = Some(value);
                    } else {
                        let case_node = children(clause).first().copied()?;
                        let case =
                            self.expression(file, case_node, lexical, host_active, depth + 1);
                        cases.push((case, value));
                    }
                }
                if cases.is_empty() {
                    return None;
                }
                let mut out = default.unwrap_or(m::Expr::Undefined);
                for (case, value) in cases.into_iter().rev() {
                    out = m::Expr::Conditional {
                        condition: Box::new(m::Expr::Binary {
                            operator: "===".into(),
                            left: Box::new(discriminant.clone()),
                            right: Box::new(case),
                        }),
                        consequent: Box::new(value),
                        alternate: Box::new(out),
                    };
                }
                Some(out)
            }
            _ => None,
        }
    }

    pub(super) fn declaration_bindings<'n>(
        file: &File,
        statement: Ast<'n>,
    ) -> Option<Vec<ConstBinding<'n>>> {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement
            .child(0)
            .is_some_and(|token| matches!(file.text(token), "const" | "let"))
        {
            return None;
        }
        let mut bindings = Vec::new();
        for declarator in children(statement) {
            if declarator.kind() != "variable_declarator" {
                return None;
            }
            let name = field(declarator, "name")?;
            if name.kind() != "identifier" {
                return None;
            }
            bindings.push(ConstBinding {
                name: file.text(name).to_owned(),
                value: field(declarator, "value").map(unwrap_expr),
                state_initial: false,
            });
        }
        (!bindings.is_empty()).then_some(bindings)
    }

    pub(super) fn bindings_expression(
        &mut self,
        file: &File,
        bindings: &[ConstBinding<'_>],
        value_node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let Some(binding) = bindings.first() else {
            let value = self.expression(file, value_node, lexical, host_active, depth + 1);
            return (!is_opaque(&value)).then_some(value);
        };
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let value = binding.value.map_or(m::Expr::Undefined, |value| {
            self.expression(file, value, lexical, host_active, depth + 1)
        });
        let inner = binding.value.map_or_else(
            || lexical.with(&binding.name),
            |value| lexical_after_value(file, lexical, &binding.name, value),
        );
        let rest = self.bindings_expression(
            file,
            &bindings[1..],
            value_node,
            &inner,
            host_active,
            depth + 1,
        )?;
        Some(m::Expr::Call {
            callee: Box::new(m::Expr::Function {
                parameters: vec![m::BindingPattern::Identifier {
                    name: binding.name.clone(),
                }],
                body: Box::new(rest),
            }),
            arguments: vec![value],
        })
    }
}

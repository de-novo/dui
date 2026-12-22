//! Owns executing statements within the analysis bounds.

use super::{
    interpreter::Interpreter,
    syntax::{children, field, first_named, named_children},
    value::{Env, Scope, V, iterated_values, truthiness},
};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    fn bind_pattern(
        &self,
        pattern: Ast<'a>,
        value: V<'a>,
        scope: &Scope<'a>,
        assign_existing: bool,
    ) -> bool {
        let bind_name = |name: &str, bound: V<'a>| {
            if assign_existing {
                scope.assign(name, bound);
            } else {
                Env::define(&scope.env, name, bound);
            }
        };
        match pattern.kind() {
            "identifier" => {
                bind_name(scope.text(pattern), value);
                true
            }
            "array_pattern" => {
                let items = match &value {
                    V::Unknown(reason) => Err(reason.clone()),
                    _ => match iterated_values(value) {
                        Some(items) => Ok(items),
                        None => return false,
                    },
                };
                let mut slot = 0usize;
                for child in children(pattern) {
                    match child.kind() {
                        "[" | "]" | "comment" => {}
                        "," => slot += 1,
                        "identifier" => {
                            let bound = match &items {
                                Ok(values) => values.get(slot).cloned().unwrap_or(V::Undefined),
                                Err(reason) => V::unknown(reason.clone()),
                            };
                            bind_name(scope.text(child), bound);
                        }
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn declare(&mut self, node: Ast<'a>, scope: &Scope<'a>) {
        for declarator in named_children(node) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let Some(name_node) = field(declarator, "name") else {
                continue;
            };
            let value = field(declarator, "value")
                .map(|value| self.eval(value, scope))
                .unwrap_or(V::Undefined);
            if !self.bind_pattern(name_node, value, scope, false) {
                self.global_unknown_effect(
                    "destructuring declaration is outside bounded first-visit analysis",
                );
            }
        }
    }

    fn hoist_functions(&mut self, statements: &[Ast<'a>], scope: &Scope<'a>) {
        for statement in statements {
            if statement.kind() != "function_declaration" {
                continue;
            }
            let Some(name) = field(*statement, "name") else {
                continue;
            };
            let value = self.function_value(*statement, scope);
            Env::define(&scope.env, scope.text(name), value);
        }
    }

    fn exec_if(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> Flow<'a> {
        let Some(condition_node) = field(node, "condition") else {
            self.global_unknown_effect("malformed if statement");
            return Flow::Normal;
        };
        let condition_node = first_named(condition_node).unwrap_or(condition_node);
        let condition = self.eval(condition_node, scope);
        match truthiness(&condition) {
            Some(true) => {
                if let Some(consequence) = field(node, "consequence") {
                    return self.exec_statement(consequence, scope);
                }
            }
            Some(false) => {
                if let Some(alternative) = field(node, "alternative")
                    && let Some(statement) = first_named(alternative)
                {
                    return self.exec_statement(statement, scope);
                }
            }
            None => {
                self.global_unknown_effect(format!(
                    "unproven script branch condition `{}`",
                    scope.text(condition_node)
                ));
                return Flow::Normal;
            }
        }
        Flow::Normal
    }

    fn exec_for_in(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> Flow<'a> {
        let operator = field(node, "operator")
            .map(|op| scope.text(op).to_owned())
            .unwrap_or_else(|| "in".into());
        if operator != "of" {
            self.global_unknown_effect("for-in enumeration is unbounded object evidence");
            return Flow::Normal;
        }
        let Some(right) = field(node, "right") else {
            self.global_unknown_effect("malformed for-of statement");
            return Flow::Normal;
        };
        let Some(left) = field(node, "left") else {
            self.global_unknown_effect("malformed for-of statement");
            return Flow::Normal;
        };
        if !matches!(left.kind(), "identifier" | "array_pattern") {
            self.global_unknown_effect(
                "destructuring for-of is outside bounded first-visit analysis",
            );
            return Flow::Normal;
        }
        let iterable = self.eval(right, scope);
        let Some(values) = iterated_values(iterable) else {
            self.global_unknown_effect("unproven for-of iterable");
            return Flow::Normal;
        };
        if values.len() > 256 {
            self.global_unknown_effect("for-of iteration exceeds the bounded analysis limit");
            return Flow::Normal;
        }
        let lexical_binding = children(node)
            .iter()
            .any(|child| matches!(child.kind(), "const" | "let"));
        for value in values {
            let iteration = if lexical_binding {
                scope.nested()
            } else {
                scope.clone()
            };
            if !self.bind_pattern(left, value, &iteration, !lexical_binding) {
                self.global_unknown_effect(
                    "destructuring for-of is outside bounded first-visit analysis",
                );
                return Flow::Normal;
            }
            if let Some(body) = field(node, "body") {
                match self.exec_statement(body, &iteration) {
                    Flow::Normal => {}
                    Flow::Break => break,
                    Flow::Continue => continue,
                    flow @ Flow::Return(_) => return flow,
                }
            }
        }
        Flow::Normal
    }

    fn exec_for(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> Flow<'a> {
        if let Some(init) = field(node, "initializer") {
            if matches!(init.kind(), "lexical_declaration" | "variable_declaration") {
                self.declare(init, scope);
            } else if init.kind() != "empty_statement" {
                self.eval(init, scope);
            }
        }
        let mut completed = true;
        for _ in 0..256 {
            let condition = field(node, "condition").and_then(|condition| {
                let mut cursor = condition.walk();
                condition
                    .named_children(&mut cursor)
                    .find(|child| child.kind() != "empty_statement")
            });
            if let Some(condition) = condition {
                let value = self.eval(condition, scope);
                match truthiness(&value) {
                    Some(true) => {}
                    Some(false) => {
                        completed = true;
                        break;
                    }
                    None => {
                        self.global_unknown_effect("unproven for-loop condition");
                        return Flow::Normal;
                    }
                }
            }
            if let Some(body) = field(node, "body") {
                match self.exec_statement(body, scope) {
                    Flow::Normal => {}
                    Flow::Break => {
                        completed = true;
                        break;
                    }
                    Flow::Continue => {}
                    flow @ Flow::Return(_) => return flow,
                }
            }
            if let Some(update) = field(node, "increment") {
                self.eval(update, scope);
            }
            completed = false;
        }
        if !completed {
            self.global_unknown_effect("for-loop iteration exceeds the bounded analysis limit");
        }
        Flow::Normal
    }

    fn exec_while(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> Flow<'a> {
        let mut completed = true;
        for _ in 0..256 {
            let Some(condition) = field(node, "condition").and_then(|c| first_named(c)) else {
                return Flow::Normal;
            };
            let value = self.eval(condition, scope);
            match truthiness(&value) {
                Some(true) => {}
                Some(false) => {
                    completed = true;
                    break;
                }
                None => {
                    self.global_unknown_effect("unproven while-loop condition");
                    return Flow::Normal;
                }
            }
            if let Some(body) = field(node, "body") {
                match self.exec_statement(body, scope) {
                    Flow::Normal => {}
                    Flow::Break => {
                        completed = true;
                        break;
                    }
                    Flow::Continue => continue,
                    flow @ Flow::Return(_) => return flow,
                }
            }
            completed = false;
        }
        if !completed {
            self.global_unknown_effect("while-loop iteration exceeds the bounded analysis limit");
        }
        Flow::Normal
    }

    fn exec_statement(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> Flow<'a> {
        if !self.spend() {
            return Flow::Normal;
        }
        match node.kind() {
            "expression_statement" => {
                if let Some(expression) = first_named(node) {
                    self.eval(expression, scope);
                }
                Flow::Normal
            }
            "lexical_declaration" | "variable_declaration" => {
                self.declare(node, scope);
                Flow::Normal
            }
            "function_declaration" => Flow::Normal,
            "statement_block" => self.exec_statements(named_children(node), scope),
            "if_statement" => self.exec_if(node, scope),
            "for_in_statement" => self.exec_for_in(node, scope),
            "for_statement" => self.exec_for(node, scope),
            "while_statement" => self.exec_while(node, scope),
            "return_statement" => first_named(node)
                .map(|value| Flow::Return(self.eval(value, scope)))
                .unwrap_or(Flow::Return(V::Undefined)),
            "break_statement" => Flow::Break,
            "continue_statement" => Flow::Continue,
            "try_statement" => field(node, "body")
                .map(|body| self.exec_statement(body, scope))
                .unwrap_or(Flow::Normal),
            "empty_statement" | "comment" => Flow::Normal,
            "throw_statement" => {
                self.global_unknown_effect(
                    "thrown script error leaves first-visit behavior unproven",
                );
                Flow::Normal
            }
            _ => {
                self.global_unknown_effect(format!(
                    "unsupported script statement `{}`",
                    scope.text(node)
                ));
                Flow::Normal
            }
        }
    }

    pub(super) fn exec_statements(
        &mut self,
        statements: Vec<Ast<'a>>,
        scope: &Scope<'a>,
    ) -> Flow<'a> {
        self.hoist_functions(&statements, scope);
        for statement in statements {
            match self.exec_statement(statement, scope) {
                Flow::Normal => {}
                flow => return flow,
            }
        }
        Flow::Normal
    }
}

pub(super) enum Flow<'a> {
    Normal,
    Break,
    Continue,
    Return(V<'a>),
}

//! Owns executing statements within the analysis bounds.

use super::{
    interpreter::Interpreter,
    syntax::{children, field, first_named, named_children, node_text},
    value::{Env, EnvRef, V, truthiness},
};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    fn bind_pattern(
        &mut self,
        pattern: Ast<'a>,
        value: V<'a>,
        env: &EnvRef<'a>,
        src: &'a str,
        assign_existing: bool,
    ) -> bool {
        let bind_name = |name: &str, bound: V<'a>| {
            if !assign_existing || !Env::assign(env, name, bound.clone()) {
                Env::define(env, name, bound);
            }
        };
        match pattern.kind() {
            "identifier" => {
                bind_name(node_text(src, pattern), value);
                true
            }
            "array_pattern" => {
                let items = match &value {
                    V::Unknown(reason) => Err(reason.clone()),
                    _ => match self.element_list_values(value) {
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
                            bind_name(node_text(src, child), bound);
                        }
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn declare(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) {
        for declarator in named_children(node) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let Some(name_node) = field(declarator, "name") else {
                continue;
            };
            let value = field(declarator, "value")
                .map(|value| self.eval(value, env, src))
                .unwrap_or(V::Undefined);
            if !self.bind_pattern(name_node, value, env, src, false) {
                self.global_unknown_effect(
                    "destructuring declaration is outside bounded first-visit analysis",
                );
            }
        }
    }

    fn hoist_functions(&mut self, statements: &[Ast<'a>], env: &EnvRef<'a>, src: &'a str) {
        for statement in statements {
            if statement.kind() != "function_declaration" {
                continue;
            }
            let Some(name) = field(*statement, "name") else {
                continue;
            };
            let value = self.function_value(*statement, env, src);
            Env::define(env, node_text(src, name), value);
        }
    }

    fn exec_if(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        let Some(condition_node) = field(node, "condition") else {
            self.global_unknown_effect("malformed if statement");
            return Flow::Normal;
        };
        let condition_node = first_named(condition_node).unwrap_or(condition_node);
        let condition = self.eval(condition_node, env, src);
        match truthiness(&condition) {
            Some(true) => {
                if let Some(consequence) = field(node, "consequence") {
                    return self.exec_statement(consequence, env, src);
                }
            }
            Some(false) => {
                if let Some(alternative) = field(node, "alternative")
                    && let Some(statement) = first_named(alternative)
                {
                    return self.exec_statement(statement, env, src);
                }
            }
            None => {
                self.global_unknown_effect(format!(
                    "unproven script branch condition `{}`",
                    node_text(src, condition_node)
                ));
                return Flow::Normal;
            }
        }
        Flow::Normal
    }

    fn iteration_values(&mut self, value: V<'a>) -> Option<Vec<V<'a>>> {
        self.element_list_values(value)
    }

    fn exec_for_in(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        let operator = field(node, "operator")
            .map(|op| node_text(src, op).to_owned())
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
        let iterable = self.eval(right, env, src);
        let Some(values) = self.iteration_values(iterable) else {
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
            let iter_env = if lexical_binding {
                Env::new(Some(env.clone()))
            } else {
                env.clone()
            };
            if !self.bind_pattern(left, value, &iter_env, src, !lexical_binding) {
                self.global_unknown_effect(
                    "destructuring for-of is outside bounded first-visit analysis",
                );
                return Flow::Normal;
            }
            if let Some(body) = field(node, "body") {
                match self.exec_statement(body, &iter_env, src) {
                    Flow::Normal => {}
                    Flow::Break => break,
                    Flow::Continue => continue,
                    flow @ Flow::Return(_) => return flow,
                }
            }
        }
        Flow::Normal
    }

    fn exec_statement(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        if !self.spend() {
            return Flow::Normal;
        }
        match node.kind() {
            "expression_statement" => {
                if let Some(expression) = first_named(node) {
                    self.eval(expression, env, src);
                }
                Flow::Normal
            }
            "lexical_declaration" | "variable_declaration" => {
                self.declare(node, env, src);
                Flow::Normal
            }
            "function_declaration" => Flow::Normal,
            "statement_block" => self.exec_statements(named_children(node), env, src),
            "if_statement" => self.exec_if(node, env, src),
            "for_in_statement" => self.exec_for_in(node, env, src),
            "for_statement" => {
                if let Some(init) = field(node, "initializer") {
                    if matches!(init.kind(), "lexical_declaration" | "variable_declaration") {
                        self.declare(init, env, src);
                    } else if init.kind() != "empty_statement" {
                        self.eval(init, env, src);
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
                        let value = self.eval(condition, env, src);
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
                        match self.exec_statement(body, env, src) {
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
                        self.eval(update, env, src);
                    }
                    completed = false;
                }
                if !completed {
                    self.global_unknown_effect(
                        "for-loop iteration exceeds the bounded analysis limit",
                    );
                }
                Flow::Normal
            }
            "while_statement" => {
                let mut completed = true;
                for _ in 0..256 {
                    let Some(condition) = field(node, "condition").and_then(|c| first_named(c))
                    else {
                        return Flow::Normal;
                    };
                    let value = self.eval(condition, env, src);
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
                        match self.exec_statement(body, env, src) {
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
                    self.global_unknown_effect(
                        "while-loop iteration exceeds the bounded analysis limit",
                    );
                }
                Flow::Normal
            }
            "return_statement" => first_named(node)
                .map(|value| Flow::Return(self.eval(value, env, src)))
                .unwrap_or(Flow::Return(V::Undefined)),
            "break_statement" => Flow::Break,
            "continue_statement" => Flow::Continue,
            "try_statement" => field(node, "body")
                .map(|body| self.exec_statement(body, env, src))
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
                    node_text(src, node)
                ));
                Flow::Normal
            }
        }
    }

    pub(super) fn exec_statements(
        &mut self,
        statements: Vec<Ast<'a>>,
        env: &EnvRef<'a>,
        src: &'a str,
    ) -> Flow<'a> {
        self.hoist_functions(&statements, env, src);
        for statement in statements {
            match self.exec_statement(statement, env, src) {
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

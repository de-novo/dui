//! Owns lowering a function body with loops and mutation to a program.

use super::{
    Compiler, MAX_DEPTH, MAX_STATEMENTS,
    binding_patterns::binding_pattern,
    lexical::{Lexical, lexical_after_value},
    opacity::has_opaque,
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

fn rooted_at_binding(expr: &m::Expr) -> bool {
    if matches!(expr, m::Expr::Binding { .. }) {
        return true;
    }
    if let m::Expr::Index { object, .. } | m::Expr::OptionalIndex { object, .. } = expr {
        return rooted_at_binding(object);
    }
    if let m::Expr::Builtin { name, arguments } = expr
        && name == "get"
    {
        return arguments.first().is_some_and(rooted_at_binding);
    }
    false
}

impl<'a> Compiler<'a> {
    pub(super) fn program_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || body.kind() != "statement_block" || !self.spend() {
            return None;
        }
        let statements = self.program_statements(
            file,
            children(body),
            lexical.clone(),
            host_active,
            depth + 1,
        )?;
        let program = m::Expr::Program { statements };
        (!has_opaque(&program)).then_some(program)
    }

    fn program_statements(
        &mut self,
        file: &File,
        statements: Vec<Ast<'_>>,
        mut lexical: Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<Vec<m::ProgramStatement>> {
        if depth >= MAX_DEPTH || statements.len() > MAX_STATEMENTS || !self.spend() {
            return None;
        }
        let mut out = Vec::new();
        for statement in statements {
            match statement.kind() {
                "return_statement" => {
                    out.push(m::ProgramStatement::Return {
                        value: first(statement).map(|value| {
                            self.expression(file, value, &lexical, host_active, depth + 1)
                        }),
                    });
                }
                "lexical_declaration" | "variable_declaration"
                    if statement
                        .child(0)
                        .is_some_and(|token| matches!(file.text(token), "const" | "let")) =>
                {
                    let mutable = statement
                        .child(0)
                        .is_some_and(|token| file.text(token) == "let");
                    for declarator in children(statement) {
                        if declarator.kind() != "variable_declarator" {
                            return None;
                        }
                        let pattern_node = field(declarator, "name")?;
                        let (pattern, names) = binding_pattern(file, pattern_node)?;
                        let value_node = field(declarator, "value").map(unwrap_expr);
                        let value = value_node.map(|value| {
                            self.expression(file, value, &lexical, host_active, depth + 1)
                        });
                        out.push(m::ProgramStatement::Declare {
                            pattern,
                            value,
                            mutable,
                        });
                        for name in &names {
                            lexical = value_node.map_or_else(
                                || lexical.with(name),
                                |value| lexical_after_value(file, &lexical, name, value),
                            );
                            if mutable {
                                lexical.program_mutables.insert(name.clone());
                            } else {
                                lexical.program_mutables.remove(name);
                            }
                        }
                    }
                }
                "if_statement" => {
                    let condition = self.expression(
                        file,
                        field(statement, "condition")?,
                        &lexical,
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
                    let consequent = self.program_statements(
                        file,
                        block(field(statement, "consequence")?),
                        lexical.clone(),
                        host_active,
                        depth + 1,
                    )?;
                    let alternate_nodes = field(statement, "alternative")
                        .and_then(|else_clause| first(else_clause))
                        .map(block)
                        .unwrap_or_default();
                    let alternate = if alternate_nodes.is_empty() {
                        Vec::new()
                    } else {
                        self.program_statements(
                            file,
                            alternate_nodes,
                            lexical.clone(),
                            host_active,
                            depth + 1,
                        )?
                    };
                    out.push(m::ProgramStatement::If {
                        condition,
                        consequent,
                        alternate,
                    });
                }
                "for_in_statement"
                    if field(statement, "operator")
                        .is_some_and(|operator| file.text(operator) == "in") =>
                {
                    let left = field(statement, "left")?;
                    let pattern_node =
                        if matches!(left.kind(), "lexical_declaration" | "variable_declaration") {
                            let declarator = children(left)
                                .into_iter()
                                .find(|child| child.kind() == "variable_declarator")?;
                            field(declarator, "name")?
                        } else {
                            left
                        };
                    let (pattern, names) = binding_pattern(file, pattern_node)?;
                    let object = self.expression(
                        file,
                        field(statement, "right")?,
                        &lexical,
                        host_active,
                        depth + 1,
                    );
                    // Pure-runtime objects are data graphs without enumerable prototype state.
                    // Enumerating their fields therefore matches for-in over the closed values
                    // this evaluator can prove; open or host-shaped objects evaluate unknown.
                    // https://tc39.es/ecma262/#sec-for-in-and-for-of-statements
                    let source = m::Expr::Builtin {
                        name: "keys".into(),
                        arguments: vec![object],
                    };
                    let mut loop_lexical = lexical.clone();
                    for name in names {
                        loop_lexical.program_mutables.remove(&name);
                        loop_lexical = loop_lexical.with(&name);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::ForOf {
                        pattern,
                        source,
                        body,
                    });
                }
                "for_in_statement"
                    if field(statement, "operator")
                        .is_some_and(|operator| file.text(operator) == "of") =>
                {
                    let left = field(statement, "left")?;
                    let pattern_node =
                        if matches!(left.kind(), "lexical_declaration" | "variable_declaration") {
                            let declarator = children(left)
                                .into_iter()
                                .find(|child| child.kind() == "variable_declarator")?;
                            field(declarator, "name")?
                        } else {
                            left
                        };
                    let (pattern, names) = binding_pattern(file, pattern_node)?;
                    let source = self.expression(
                        file,
                        field(statement, "right")?,
                        &lexical,
                        host_active,
                        depth + 1,
                    );
                    let mut loop_lexical = lexical.clone();
                    for name in names {
                        loop_lexical.program_mutables.remove(&name);
                        loop_lexical = loop_lexical.with(&name);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::ForOf {
                        pattern,
                        source,
                        body,
                    });
                }
                "try_statement" => {
                    // Bounded operations do not have a general throw channel. Compiling the
                    // try body and rejecting exceptional/unknown evaluation is conservative:
                    // inputs that rely on the catch arm stay unproven, while inputs for which
                    // no operation throws keep their exact JavaScript result. Finally blocks
                    // have additional control-flow merging rules and remain outside the subset.
                    if children(statement)
                        .iter()
                        .any(|child| child.kind() == "finally_clause")
                    {
                        return None;
                    }
                    let body = field(statement, "body")?;
                    if body.kind() != "statement_block" {
                        return None;
                    }
                    let statements = self.program_statements(
                        file,
                        children(body),
                        lexical.clone(),
                        host_active,
                        depth + 1,
                    )?;
                    out.extend(statements);
                }
                "switch_statement" => {
                    let discriminant_node = field(statement, "value").map(unwrap_expr)?;
                    let discriminant =
                        self.expression(file, discriminant_node, &lexical, host_active, depth + 1);
                    fn case_statements<'n>(
                        file: &File,
                        clause: Ast<'n>,
                        skip_value: bool,
                    ) -> Option<Vec<Ast<'n>>> {
                        let nodes = children(clause);
                        let nodes = if skip_value {
                            nodes.get(1..)?.to_vec()
                        } else {
                            nodes
                        };
                        let last = nodes.last()?;
                        if last.kind() == "return_statement" {
                            return Some(nodes);
                        }
                        if last.kind() == "break_statement" {
                            return Some(nodes[..nodes.len() - 1].to_vec());
                        }
                        // A case that falls through observes the next case's statements. That
                        // control flow is outside this bounded subset rather than something to
                        // approximate as independent branches.
                        let _ = file;
                        None
                    }
                    let mut cases = Vec::new();
                    let mut default = None;
                    for clause in children(field(statement, "body")?) {
                        match clause.kind() {
                            "switch_case" => {
                                let value_node = children(clause).first().copied()?;
                                let value = self.expression(
                                    file,
                                    value_node,
                                    &lexical,
                                    host_active,
                                    depth + 1,
                                );
                                let nodes = case_statements(file, clause, true)?;
                                let body = self.program_statements(
                                    file,
                                    nodes,
                                    lexical.clone(),
                                    host_active,
                                    depth + 1,
                                )?;
                                cases.push((value, body));
                            }
                            "switch_default" => {
                                if default.is_some() {
                                    return None;
                                }
                                let nodes = case_statements(file, clause, false)?;
                                default = Some(self.program_statements(
                                    file,
                                    nodes,
                                    lexical.clone(),
                                    host_active,
                                    depth + 1,
                                )?);
                            }
                            _ => return None,
                        }
                    }
                    let mut alternate = default.unwrap_or_default();
                    for (value, consequent) in cases.into_iter().rev() {
                        alternate = vec![m::ProgramStatement::If {
                            condition: m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(discriminant.clone()),
                                right: Box::new(value),
                            },
                            consequent,
                            alternate,
                        }];
                    }
                    if let Some(statement) = alternate.into_iter().next() {
                        out.push(statement);
                    }
                }
                "for_statement" => {
                    let mut loop_lexical = lexical.clone();
                    let mut init = Vec::new();
                    if let Some(initializer) = field(statement, "initializer") {
                        if matches!(
                            initializer.kind(),
                            "lexical_declaration" | "variable_declaration"
                        ) {
                            if !initializer
                                .child(0)
                                .is_some_and(|token| matches!(file.text(token), "const" | "let"))
                            {
                                return None;
                            }
                            let mutable = initializer
                                .child(0)
                                .is_some_and(|token| file.text(token) == "let");
                            for declarator in children(initializer) {
                                if declarator.kind() != "variable_declarator" {
                                    return None;
                                }
                                let pattern_node = field(declarator, "name")?;
                                let (pattern, names) = binding_pattern(file, pattern_node)?;
                                let value_node = field(declarator, "value").map(unwrap_expr);
                                let value = value_node.map(|value| {
                                    self.expression(
                                        file,
                                        value,
                                        &loop_lexical,
                                        host_active,
                                        depth + 1,
                                    )
                                });
                                init.push(m::ProgramStatement::Declare {
                                    pattern,
                                    value,
                                    mutable,
                                });
                                for name in &names {
                                    loop_lexical = value_node.map_or_else(
                                        || loop_lexical.with(name),
                                        |value| {
                                            lexical_after_value(file, &loop_lexical, name, value)
                                        },
                                    );
                                    if mutable {
                                        loop_lexical.program_mutables.insert(name.clone());
                                    } else {
                                        loop_lexical.program_mutables.remove(name);
                                    }
                                }
                            }
                        } else {
                            init.push(self.program_expression_statement(
                                file,
                                unwrap_expr(initializer),
                                &loop_lexical,
                                host_active,
                                depth + 1,
                            )?);
                        }
                    }
                    let condition = field(statement, "condition").map(|condition| {
                        self.expression(file, condition, &loop_lexical, host_active, depth + 1)
                    });
                    let mut update = Vec::new();
                    if let Some(increment) = field(statement, "increment") {
                        update.push(self.program_expression_statement(
                            file,
                            unwrap_expr(increment),
                            &loop_lexical,
                            host_active,
                            depth + 1,
                        )?);
                    }
                    let body_node = field(statement, "body")?;
                    let body_nodes = if body_node.kind() == "statement_block" {
                        children(body_node)
                    } else {
                        vec![body_node]
                    };
                    let body = self.program_statements(
                        file,
                        body_nodes,
                        loop_lexical,
                        host_active,
                        depth + 1,
                    )?;
                    out.push(m::ProgramStatement::For {
                        init,
                        condition,
                        update,
                        body,
                    });
                }
                "continue_statement" => out.push(m::ProgramStatement::Continue),
                "break_statement" => out.push(m::ProgramStatement::Break),
                "expression_statement" => {
                    let expression = first(statement).map(unwrap_expr)?;
                    out.push(self.program_expression_statement(
                        file,
                        expression,
                        &lexical,
                        host_active,
                        depth + 1,
                    )?);
                }
                _ => return None,
            }
        }
        Some(out)
    }

    fn program_expression_statement(
        &mut self,
        file: &File,
        expression: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::ProgramStatement> {
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        if expression.kind() == "call_expression"
            && let Some(function) = field(expression, "function")
            && function.kind() == "member_expression"
            && let Some(property) = file.name(function, "property")
            && let Some(receiver_node) = field(function, "object")
            && let Some(arguments_node) = field(expression, "arguments")
        {
            let argument_nodes = children(arguments_node);
            let receiver = self.expression(file, receiver_node, lexical, host_active, depth + 1);
            let compile_arguments = |compiler: &mut Self| {
                argument_nodes
                    .iter()
                    .map(|argument| {
                        compiler.expression(file, *argument, lexical, host_active, depth + 1)
                    })
                    .collect::<Vec<_>>()
            };
            match (property, argument_nodes.len()) {
                ("push", 1..) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a collection outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    return Some(m::ProgramStatement::Push {
                        target: receiver,
                        values: compile_arguments(self),
                    });
                }
                ("add", 1) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a set outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    let mut values = compile_arguments(self);
                    return Some(m::ProgramStatement::SetAdd {
                        target: receiver,
                        value: values.pop()?,
                    });
                }
                ("set", 2) => {
                    if !rooted_at_binding(&receiver) {
                        self.record_unrepresentable(
                            file,
                            expression,
                            "Mutating a map outside the current pure program cannot be represented; expression remains unresolved.".into(),
                        );
                        return None;
                    }
                    let mut values = compile_arguments(self);
                    let value = values.pop()?;
                    let key = values.pop()?;
                    return Some(m::ProgramStatement::MapSet {
                        target: receiver,
                        key,
                        value,
                    });
                }
                _ => {}
            }
        }
        if matches!(
            expression.kind(),
            "assignment_expression" | "augmented_assignment_expression"
        ) {
            let left = unwrap_expr(field(expression, "left")?);
            if left.kind() == "subscript_expression" {
                let object = unwrap_expr(field(left, "object")?);
                if object.kind() != "identifier"
                    || !lexical.copy_mutable_objects.contains(file.text(object))
                {
                    return None;
                }
                let name = file.text(object).to_owned();
                let right = self.expression(
                    file,
                    field(expression, "right")?,
                    lexical,
                    host_active,
                    depth + 1,
                );
                if expression.kind() != "assignment_expression" {
                    return None;
                }
                return Some(m::ProgramStatement::Assign {
                    name: name.clone(),
                    value: m::Expr::Builtin {
                        name: "objectSet".into(),
                        arguments: vec![
                            m::Expr::Binding { name, path: vec![] },
                            self.expression(
                                file,
                                field(left, "index")?,
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                            right,
                        ],
                    },
                });
            }
            if left.kind() != "identifier" {
                return None;
            }
            let name = file.text(left).to_owned();
            if !lexical.program_mutables.contains(&name) {
                self.record_unrepresentable(
                    file,
                    expression,
                    format!(
                        "Assignment to `{name}` mutates a binding outside the current pure program; expression remains unresolved."
                    ),
                );
                return None;
            }
            let right = self.expression(
                file,
                field(expression, "right")?,
                lexical,
                host_active,
                depth + 1,
            );
            let value = if expression.kind() == "augmented_assignment_expression" {
                let operator = file
                    .name(expression, "operator")
                    .or_else(|| {
                        children(expression)
                            .iter()
                            .map(|child| file.text(*child))
                            .find(|text| text.ends_with('=') && text.len() > 1)
                    })?
                    .trim_end_matches('=')
                    .to_owned();
                if !matches!(operator.as_str(), "+" | "-" | "*" | "/" | "%") {
                    return None;
                }
                m::Expr::Binary {
                    operator,
                    left: Box::new(m::Expr::Binding {
                        name: name.clone(),
                        path: vec![],
                    }),
                    right: Box::new(right),
                }
            } else {
                right
            };
            return Some(m::ProgramStatement::Assign { name, value });
        }
        // Expression statements outside the explicit mutation forms are not part of the
        // bounded subset: even if their value is unused, rejecting them keeps host calls
        // and unknown side effects unproven rather than silently skipped.
        None
    }
}

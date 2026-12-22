//! Owns lowering a function body with loops and mutation to a program.

use super::{
    Compiler, MAX_DEPTH, MAX_STATEMENTS,
    binding_patterns::binding_pattern,
    lexical::{Lexical, Scope},
    model_values::{binary, binding, builtin, literal},
    opacity::has_opaque,
    syntax_facts::{block_statements, declaration_keyword, else_statements},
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

/// The statements of a switch clause that does not fall through. A case that falls through
/// observes the next case's statements. That control flow is outside this bounded subset
/// rather than something to approximate as independent branches.
fn clause_statements<'t, 'n>(statements: &'n [Ast<'t>]) -> Option<&'n [Ast<'t>]> {
    let (last, before) = statements.split_last()?;
    match last.kind() {
        "return_statement" => Some(statements),
        "break_statement" => Some(before),
        _ => None,
    }
}

/// The arithmetic operator of `name += value`.
fn augmented_operator(file: &File, assignment: Ast<'_>) -> Option<String> {
    let operator = file
        .name(assignment, "operator")
        .or_else(|| {
            children(assignment)
                .iter()
                .map(|child| file.text(*child))
                .find(|text| text.ends_with('=') && text.len() > 1)
        })?
        .trim_end_matches('=');
    matches!(operator, "+" | "-" | "*" | "/" | "%").then(|| operator.to_owned())
}

impl<'a> Compiler<'a> {
    pub(super) fn program_body(&mut self, scope: Scope<'_>, body: Ast<'_>) -> Option<m::Expr> {
        if scope.depth >= MAX_DEPTH || body.kind() != "statement_block" || !self.spend() {
            return None;
        }
        let statements = self.program_statements(scope.deeper(), &children(body))?;
        let program = m::Expr::Program { statements };
        (!has_opaque(&program)).then_some(program)
    }

    fn program_statements(
        &mut self,
        scope: Scope<'_>,
        statements: &[Ast<'_>],
    ) -> Option<Vec<m::ProgramStatement>> {
        if scope.depth >= MAX_DEPTH || statements.len() > MAX_STATEMENTS || !self.spend() {
            return None;
        }
        let mut lexical = scope.lexical.clone();
        let mut out = Vec::new();
        for statement in statements {
            if declaration_keyword(scope.file, *statement).is_some() {
                out.extend(self.program_declarations(scope, *statement, &mut lexical)?);
            } else {
                out.extend(self.program_statement(scope.with_lexical(&lexical), *statement)?);
            }
        }
        Some(out)
    }

    /// Lower a `const` or `let` declaration and bind its names in `lexical`.
    fn program_declarations(
        &mut self,
        scope: Scope<'_>,
        declaration: Ast<'_>,
        lexical: &mut Lexical,
    ) -> Option<Vec<m::ProgramStatement>> {
        let mutable = declaration_keyword(scope.file, declaration)? == "let";
        let mut out = Vec::new();
        for declarator in children(declaration) {
            if declarator.kind() != "variable_declarator" {
                return None;
            }
            let (pattern, names) = binding_pattern(scope.file, field(declarator, "name")?)?;
            let value_node = field(declarator, "value").map(unwrap_expr);
            let value = value_node.map(|value| self.operand(scope.with_lexical(lexical), value));
            out.push(m::ProgramStatement::Declare {
                pattern,
                value,
                mutable,
            });
            for name in names {
                *lexical = lexical.after_value(scope.file, &name, value_node);
                if mutable {
                    lexical.program_mutables.insert(name);
                } else {
                    lexical.program_mutables.remove(&name);
                }
            }
        }
        Some(out)
    }

    fn program_statement(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
    ) -> Option<Vec<m::ProgramStatement>> {
        let lowered = match statement.kind() {
            "return_statement" => m::ProgramStatement::Return {
                value: first(statement).map(|value| self.operand(scope, value)),
            },
            "if_statement" => {
                let condition = self.operand(scope, field(statement, "condition")?);
                let consequent = block_statements(field(statement, "consequence")?);
                let consequent = self.program_statements(scope.deeper(), &consequent)?;
                let alternate = else_statements(statement);
                let alternate = if alternate.is_empty() {
                    Vec::new()
                } else {
                    self.program_statements(scope.deeper(), &alternate)?
                };
                m::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                }
            }
            "for_in_statement" => self.for_each_statement(scope, statement)?,
            "for_statement" => self.for_statement(scope, statement)?,
            "try_statement" => return self.try_statement(scope, statement),
            "switch_statement" => {
                return self.switch_statement(scope, statement);
            }
            "continue_statement" => m::ProgramStatement::Continue,
            "break_statement" => m::ProgramStatement::Break,
            "expression_statement" => {
                self.mutation(scope.deeper(), first(statement).map(unwrap_expr)?)?
            }
            _ => return None,
        };
        Some(vec![lowered])
    }

    /// `for … of` and `for … in`.
    fn for_each_statement(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
    ) -> Option<m::ProgramStatement> {
        let over_keys = match scope.file.name(statement, "operator")? {
            "in" => true,
            "of" => false,
            _ => return None,
        };
        let left = field(statement, "left")?;
        let pattern = if matches!(left.kind(), "lexical_declaration" | "variable_declaration") {
            let declarator = children(left)
                .into_iter()
                .find(|child| child.kind() == "variable_declarator")?;
            field(declarator, "name")?
        } else {
            left
        };
        let (pattern, names) = binding_pattern(scope.file, pattern)?;
        let iterated = self.operand(scope, field(statement, "right")?);
        // Pure-runtime objects are data graphs without enumerable prototype state.
        // Enumerating their fields therefore matches for-in over the closed values
        // this evaluator can prove; open or host-shaped objects evaluate unknown.
        // https://tc39.es/ecma262/#sec-for-in-and-for-of-statements
        let source = if over_keys {
            builtin("keys", vec![iterated])
        } else {
            iterated
        };
        let mut lexical = scope.lexical.clone();
        for name in names {
            lexical.program_mutables.remove(&name);
            lexical = lexical.with(&name);
        }
        let body = self.program_statements(
            scope.deeper().with_lexical(&lexical),
            &block_statements(field(statement, "body")?),
        )?;
        Some(m::ProgramStatement::ForOf {
            pattern,
            source,
            body,
        })
    }

    fn for_statement(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
    ) -> Option<m::ProgramStatement> {
        let mut lexical = scope.lexical.clone();
        let init = match field(statement, "initializer") {
            Some(initializer)
                if matches!(
                    initializer.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) =>
            {
                self.program_declarations(scope, initializer, &mut lexical)?
            }
            Some(initializer) => vec![self.mutation(scope.deeper(), unwrap_expr(initializer))?],
            None => vec![],
        };
        let scope = scope.with_lexical(&lexical);
        let condition =
            field(statement, "condition").map(|condition| self.operand(scope, condition));
        let update = match field(statement, "increment") {
            Some(increment) => vec![self.mutation(scope.deeper(), unwrap_expr(increment))?],
            None => vec![],
        };
        let body = block_statements(field(statement, "body")?);
        Some(m::ProgramStatement::For {
            init,
            condition,
            update,
            body: self.program_statements(scope.deeper(), &body)?,
        })
    }

    /// Bounded operations do not have a general throw channel. Compiling the try body and
    /// rejecting exceptional/unknown evaluation is conservative: inputs that rely on the catch
    /// arm stay unproven, while inputs for which no operation throws keep their exact
    /// JavaScript result. Finally blocks have additional control-flow merging rules and remain
    /// outside the subset.
    fn try_statement(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
    ) -> Option<Vec<m::ProgramStatement>> {
        let body = field(statement, "body")?;
        if body.kind() != "statement_block"
            || children(statement)
                .iter()
                .any(|child| child.kind() == "finally_clause")
        {
            return None;
        }
        self.program_statements(scope.deeper(), &children(body))
    }

    /// A switch as nested `if` statements.
    fn switch_statement(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
    ) -> Option<Vec<m::ProgramStatement>> {
        let discriminant = self.operand(scope, field(statement, "value").map(unwrap_expr)?);
        let mut cases = Vec::new();
        let mut default = None;
        for clause in children(field(statement, "body")?) {
            let nodes = children(clause);
            match clause.kind() {
                "switch_case" => {
                    let (value, body) = nodes.split_first()?;
                    let value = self.operand(scope, *value);
                    let body = clause_statements(body)?;
                    cases.push((value, self.program_statements(scope.deeper(), body)?));
                }
                "switch_default" if default.is_none() => {
                    let body = clause_statements(&nodes)?;
                    default = Some(self.program_statements(scope.deeper(), body)?);
                }
                _ => return None,
            }
        }
        let default = default.unwrap_or_default();
        if cases.is_empty() && default.len() > 1 {
            // The clause is a block of its own, so its declarations must not reach what follows.
            return Some(vec![m::ProgramStatement::If {
                condition: literal(true),
                consequent: default,
                alternate: Vec::new(),
            }]);
        }
        Some(
            cases
                .into_iter()
                .rev()
                .fold(default, |alternate, (value, consequent)| {
                    vec![m::ProgramStatement::If {
                        condition: binary("===", discriminant.clone(), value),
                        consequent,
                        alternate,
                    }]
                }),
        )
    }

    /// Expression statements outside the explicit mutation forms are not part of the
    /// bounded subset: even if their value is unused, rejecting them keeps host calls
    /// and unknown side effects unproven rather than silently skipped.
    fn mutation(&mut self, scope: Scope<'_>, expression: Ast<'_>) -> Option<m::ProgramStatement> {
        if scope.depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        match expression.kind() {
            "call_expression" => self.collection_mutation(scope, expression),
            "assignment_expression" | "augmented_assignment_expression" => {
                self.assignment(scope, expression)
            }
            _ => None,
        }
    }

    fn collection_mutation(
        &mut self,
        scope: Scope<'_>,
        expression: Ast<'_>,
    ) -> Option<m::ProgramStatement> {
        let function = field(expression, "function")?;
        if function.kind() != "member_expression" {
            return None;
        }
        let method = scope.file.name(function, "property")?;
        let receiver = field(function, "object")?;
        let arguments = children(field(expression, "arguments")?);
        let target = self.operand(scope, receiver);
        let kind = match (method, arguments.len()) {
            ("push", 1..) => "collection",
            ("add", 1) => "set",
            ("set", 2) => "map",
            _ => return None,
        };
        if !rooted_at_binding(&target) {
            self.record_unrepresentable(
                scope.file,
                expression,
                format!(
                    "Mutating a {kind} outside the current pure program cannot be represented; expression remains unresolved."
                ),
            );
            return None;
        }
        let mut values: Vec<_> = arguments
            .iter()
            .map(|argument| self.operand(scope, *argument))
            .collect();
        match method {
            "push" => Some(m::ProgramStatement::Push { target, values }),
            "add" => Some(m::ProgramStatement::SetAdd {
                target,
                value: values.pop()?,
            }),
            _ => {
                let value = values.pop()?;
                Some(m::ProgramStatement::MapSet {
                    target,
                    key: values.pop()?,
                    value,
                })
            }
        }
    }

    fn assignment(&mut self, scope: Scope<'_>, expression: Ast<'_>) -> Option<m::ProgramStatement> {
        let file = scope.file;
        let left = unwrap_expr(field(expression, "left")?);
        if left.kind() == "subscript_expression" {
            return self.indexed_assignment(scope, expression, left);
        }
        if left.kind() != "identifier" {
            return None;
        }
        let name = file.text(left).to_owned();
        if !scope.lexical.program_mutables.contains(&name) {
            self.record_unrepresentable(
                file,
                expression,
                format!(
                    "Assignment to `{name}` mutates a binding outside the current pure program; expression remains unresolved."
                ),
            );
            return None;
        }
        let right = self.operand(scope, field(expression, "right")?);
        let value = if expression.kind() == "augmented_assignment_expression" {
            let operator = augmented_operator(file, expression)?;
            binary(&operator, binding(&name), right)
        } else {
            right
        };
        Some(m::ProgramStatement::Assign { name, value })
    }

    /// `object[key] = value` on an object that nothing else refers to.
    fn indexed_assignment(
        &mut self,
        scope: Scope<'_>,
        expression: Ast<'_>,
        left: Ast<'_>,
    ) -> Option<m::ProgramStatement> {
        let object = unwrap_expr(field(left, "object")?);
        let name = scope.file.text(object);
        if object.kind() != "identifier" || !scope.lexical.copy_mutable_objects.contains(name) {
            return None;
        }
        let value = self.operand(scope, field(expression, "right")?);
        if expression.kind() != "assignment_expression" {
            return None;
        }
        let key = self.operand(scope, field(left, "index")?);
        Some(m::ProgramStatement::Assign {
            name: name.to_owned(),
            value: builtin("objectSet", vec![binding(name), key, value]),
        })
    }
}

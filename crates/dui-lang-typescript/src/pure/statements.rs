//! Owns lowering a function body without loops to one nested expression.

use super::{
    Compiler, MAX_DEPTH, MAX_STATEMENTS,
    lexical::Scope,
    model_values::{binary, binding, bound, builtin, conditional},
    opacity::{has_opaque, is_opaque},
    react_api::react_hook_call,
    syntax_facts::{block_statements, declaration_keyword, else_statements},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) struct ConstBinding<'n> {
    name: String,
    value: Option<Ast<'n>>,
    /// Whether `value` is a `useState` call that stands for its initial value.
    state_initial: bool,
}

impl<'n> ConstBinding<'n> {
    fn evaluated(&self) -> Option<Ast<'n>> {
        if self.state_initial {
            self.value
                .and_then(|call| field(call, "arguments"))
                .and_then(first)
        } else {
            self.value
        }
    }
}

/// What is evaluated once a list of bindings is in place.
#[derive(Clone, Copy)]
pub(super) enum Continuation<'t, 'n> {
    Statements(&'n [Ast<'t>]),
    Value(Ast<'t>),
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

/// The names a `const` or `let` declaration gives plain identifiers.
pub(super) fn declaration_bindings<'n>(
    file: &File,
    statement: Ast<'n>,
) -> Option<Vec<ConstBinding<'n>>> {
    declaration_keyword(file, statement)?;
    let bindings: Vec<_> = children(statement)
        .into_iter()
        .map(|declarator| {
            let name = field(declarator, "name").filter(|name| name.kind() == "identifier")?;
            (declarator.kind() == "variable_declarator").then(|| ConstBinding {
                name: file.text(name).to_owned(),
                value: field(declarator, "value").map(unwrap_expr),
                state_initial: false,
            })
        })
        .collect::<Option<_>>()?;
    (!bindings.is_empty()).then_some(bindings)
}

/// `name.add(argument)`
fn set_add<'n>(file: &File, expression: Ast<'n>) -> Option<(Ast<'n>, Ast<'n>)> {
    let function = field(expression, "function").filter(|function| {
        expression.kind() == "call_expression"
            && function.kind() == "member_expression"
            && file.name(*function, "property") == Some("add")
    })?;
    let object = field(function, "object").map(unwrap_expr)?;
    let arguments = children(field(expression, "arguments")?);
    match arguments.as_slice() {
        [argument] if object.kind() == "identifier" => Some((object, *argument)),
        _ => None,
    }
}

impl<'a> Compiler<'a> {
    pub(super) fn statements_expression(
        &mut self,
        scope: Scope<'_>,
        statements: &[Ast<'_>],
    ) -> Option<m::Expr> {
        let (statement, tail) = statements.split_first()?;
        if scope.depth >= MAX_DEPTH || statements.len() > MAX_STATEMENTS || !self.spend() {
            return None;
        }
        match statement.kind() {
            "return_statement" => Some(
                first(*statement).map_or(m::Expr::Undefined, |value| self.operand(scope, value)),
            ),
            "lexical_declaration" | "variable_declaration" => {
                let bindings = self.state_aware_bindings(scope.file, *statement)?;
                self.with_bindings(scope.deeper(), &bindings, Continuation::Statements(tail))
            }
            "expression_statement" => {
                self.effect_expression(scope, first(*statement).map(unwrap_expr)?, tail)
            }
            "if_statement" => self.branch_expression(scope, *statement, tail),
            "switch_statement" if tail.is_empty() => self.switch_expression(scope, *statement),
            _ => None,
        }
    }

    /// The bindings of a declaration. On a first visit, `const [state] = useState(initial)`
    /// binds `state` to the initial value.
    fn state_aware_bindings<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
    ) -> Option<Vec<ConstBinding<'n>>> {
        declaration_keyword(file, statement)?;
        children(statement)
            .into_iter()
            .map(|declarator| {
                if declarator.kind() != "variable_declarator" {
                    return None;
                }
                let name = field(declarator, "name")?;
                let value = field(declarator, "value").map(unwrap_expr);
                if name.kind() == "identifier" {
                    return Some(ConstBinding {
                        name: file.text(name).to_owned(),
                        value,
                        state_initial: false,
                    });
                }
                let holds_state = self.first_visit_hooks
                    && name.kind() == "array_pattern"
                    && value.is_some_and(|value| react_hook_call(file, value, &["useState"]));
                if !holds_state {
                    return None;
                }
                let state = children(name)
                    .into_iter()
                    .find(|child| child.kind() == "identifier")?;
                Some(ConstBinding {
                    name: file.text(state).to_owned(),
                    value,
                    state_initial: true,
                })
            })
            .collect()
    }

    pub(super) fn with_bindings(
        &mut self,
        scope: Scope<'_>,
        bindings: &[ConstBinding<'_>],
        then: Continuation<'_, '_>,
    ) -> Option<m::Expr> {
        let Some((binding, rest)) = bindings.split_first() else {
            return match then {
                Continuation::Statements(tail) => self.statements_expression(scope.deeper(), tail),
                Continuation::Value(node) => {
                    let value = self.operand(scope, node);
                    (!is_opaque(&value)).then_some(value)
                }
            };
        };
        if scope.depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let value = binding
            .evaluated()
            .map_or(m::Expr::Undefined, |value| self.operand(scope, value));
        let inner = scope
            .lexical
            .after_value(scope.file, &binding.name, binding.value);
        let body = self.with_bindings(scope.deeper().with_lexical(&inner), rest, then)?;
        Some(bound(&binding.name, value, body))
    }

    /// An expression statement followed by `tail`.
    fn effect_expression(
        &mut self,
        scope: Scope<'_>,
        expression: Ast<'_>,
        tail: &[Ast<'_>],
    ) -> Option<m::Expr> {
        let file = scope.file;
        if self.first_visit_hooks
            && react_hook_call(file, expression, &["useEffect", "useLayoutEffect"])
        {
            return self.statements_expression(scope.deeper(), tail);
        }
        if let Some((object, argument)) = set_add(file, expression) {
            let name = self.reassignable(scope, object)?;
            let argument = self.operand(scope, argument);
            let value = builtin("setAdd", vec![binding(name), argument]);
            let inner = scope.lexical.with(name);
            let body = self.statements_expression(scope.deeper().with_lexical(&inner), tail)?;
            return Some(bound(name, value, body));
        }
        if expression.kind() != "assignment_expression" {
            // A pure expression statement still has to be evaluated before control
            // reaches the next statement, but its unused value cannot affect the
            // render result. Keep host/unknown expressions rejected via has_opaque.
            return self.skip_proven(scope, expression, tail);
        }
        let left = unwrap_expr(field(expression, "left")?);
        let right = field(expression, "right");
        // React's displayName is debugging metadata and does not participate in
        // rendering. If its value itself is pure, the assignment can be skipped
        // without changing the modeled render result; other member writes stay unsupported.
        if left.kind() == "member_expression" && file.name(left, "property") == Some("displayName")
        {
            return self.skip_proven(scope, right?, tail);
        }
        if left.kind() != "identifier" {
            return None;
        }
        let name = self.reassignable(scope, left)?;
        let value = self.operand(scope, right?);
        let inner = scope.lexical.after_value(file, name, right);
        let body = self.statements_expression(scope.deeper().with_lexical(&inner), tail)?;
        Some(bound(name, value, body))
    }

    /// The name of a local that no closure can observe while it changes.
    fn reassignable<'s>(&self, scope: Scope<'s>, identifier: Ast<'_>) -> Option<&'s str> {
        let name = scope.file.text(identifier);
        (scope.lexical.contains(name) && !scope.lexical.captured.contains(name)).then_some(name)
    }

    fn skip_proven(
        &mut self,
        scope: Scope<'_>,
        unused: Ast<'_>,
        tail: &[Ast<'_>],
    ) -> Option<m::Expr> {
        let value = self.operand(scope, unused);
        if has_opaque(&value) {
            return None;
        }
        self.statements_expression(scope.deeper(), tail)
    }

    /// An `if` whose arms each continue with the statements after it.
    fn branch_expression(
        &mut self,
        scope: Scope<'_>,
        statement: Ast<'_>,
        tail: &[Ast<'_>],
    ) -> Option<m::Expr> {
        let condition = self.operand(scope, field(statement, "condition")?);
        let mut arm = |mut statements: Vec<_>| {
            statements.extend(tail);
            (!statements.is_empty()).then(|| {
                self.statements_expression(scope.deeper(), &statements)
                    .unwrap_or_else(|| opaque_statements(scope.file, &statements))
            })
        };
        let consequent = arm(block_statements(field(statement, "consequence")?));
        let alternate = arm(else_statements(statement))?;
        let consequent = consequent.unwrap_or_else(|| opaque_statements(scope.file, &[]));
        Some(conditional(condition, consequent, alternate))
    }

    /// A switch in which every clause returns, as nested conditionals.
    fn switch_expression(&mut self, scope: Scope<'_>, statement: Ast<'_>) -> Option<m::Expr> {
        let discriminant = self.operand(scope, field(statement, "value").map(unwrap_expr)?);
        let mut cases = Vec::new();
        let mut default = None;
        for clause in children(field(statement, "body")?) {
            let nodes = children(clause);
            let (case, statements) = match clause.kind() {
                "switch_case" => nodes
                    .split_first()
                    .map(|(case, rest)| (Some(*case), rest))?,
                "switch_default" => (None, nodes.as_slice()),
                _ => return None,
            };
            if statements.last()?.kind() != "return_statement" {
                return None;
            }
            let value = self.statements_expression(scope.deeper(), statements)?;
            match case {
                Some(case) => cases.push((self.operand(scope, case), value)),
                None if default.is_none() => default = Some(value),
                None => return None,
            }
        }
        if cases.is_empty() {
            return None;
        }
        let default = default.unwrap_or(m::Expr::Undefined);
        Some(
            cases
                .into_iter()
                .rev()
                .fold(default, |alternate, (case, value)| {
                    conditional(binary("===", discriminant.clone(), case), value, alternate)
                }),
        )
    }
}

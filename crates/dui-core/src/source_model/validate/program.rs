//! Checks the statements of a local program.

use super::check::Check;
use super::scope::Scope;

impl<'a> Check<'a> {
    pub(super) fn program_statements(
        &mut self,
        pointer: &str,
        statements: &'a [crate::source_model::ProgramStatement],
        scope: &Scope<'a>,
    ) {
        let mut inner = scope.clone();
        for (index, statement) in statements.iter().enumerate() {
            let statement_pointer = format!("{pointer}/{index}");
            match statement {
                crate::source_model::ProgramStatement::Declare {
                    pattern,
                    value,
                    mutable: _,
                } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value, &inner);
                    }
                    for name in binding_names(pattern) {
                        self.non_empty(&statement_pointer, name);
                        inner.bindings.insert(name);
                    }
                }
                crate::source_model::ProgramStatement::Assign { name, value } => {
                    self.non_empty(format!("{statement_pointer}/name"), name);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
                crate::source_model::ProgramStatement::Evaluate { expression } => {
                    self.expr(
                        &format!("{statement_pointer}/expression"),
                        expression,
                        &inner,
                    );
                }
                crate::source_model::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    self.expr(&format!("{statement_pointer}/condition"), condition, &inner);
                    self.program_statements(
                        &format!("{statement_pointer}/consequent"),
                        consequent,
                        &inner,
                    );
                    self.program_statements(
                        &format!("{statement_pointer}/alternate"),
                        alternate,
                        &inner,
                    );
                }
                crate::source_model::ProgramStatement::ForOf {
                    pattern,
                    source,
                    body,
                } => {
                    self.expr(&format!("{statement_pointer}/source"), source, &inner);
                    let mut loop_scope = inner.clone();
                    for name in binding_names(pattern) {
                        self.non_empty(&statement_pointer, name);
                        loop_scope.bindings.insert(name);
                    }
                    self.program_statements(
                        &format!("{statement_pointer}/body"),
                        body,
                        &loop_scope,
                    );
                }
                crate::source_model::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    let mut loop_scope = inner.clone();
                    self.program_statements(
                        &format!("{statement_pointer}/init"),
                        init,
                        &loop_scope,
                    );
                    // The scoped validator above cannot report back the names introduced by
                    // a classic loop initializer. Re-read the declarative shapes here so the
                    // condition, update, and body resolve the same lexical loop variables.
                    for statement in init {
                        if let crate::source_model::ProgramStatement::Declare { pattern, .. } =
                            statement
                        {
                            for name in binding_names(pattern) {
                                loop_scope.bindings.insert(name);
                            }
                        }
                    }
                    if let Some(condition) = condition {
                        self.expr(
                            &format!("{statement_pointer}/condition"),
                            condition,
                            &loop_scope,
                        );
                    }
                    self.program_statements(
                        &format!("{statement_pointer}/update"),
                        update,
                        &loop_scope,
                    );
                    self.program_statements(
                        &format!("{statement_pointer}/body"),
                        body,
                        &loop_scope,
                    );
                }
                crate::source_model::ProgramStatement::Continue
                | crate::source_model::ProgramStatement::Break => {}
                crate::source_model::ProgramStatement::Return { value } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value, &inner);
                    }
                }
                crate::source_model::ProgramStatement::Push { target, values } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    for (value_index, value) in values.iter().enumerate() {
                        self.expr(
                            &format!("{statement_pointer}/values/{value_index}"),
                            value,
                            &inner,
                        );
                    }
                }
                crate::source_model::ProgramStatement::SetAdd { target, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
                crate::source_model::ProgramStatement::MapSet { target, key, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    self.expr(&format!("{statement_pointer}/key"), key, &inner);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
            }
        }
    }
}

pub(super) fn binding_names(pattern: &crate::source_model::BindingPattern) -> Vec<&str> {
    match pattern {
        crate::source_model::BindingPattern::Identifier { name } => vec![name.as_str()],
        crate::source_model::BindingPattern::Rest { name } => vec![name.as_str()],
        crate::source_model::BindingPattern::Object {
            properties, rest, ..
        } => properties
            .values()
            .map(String::as_str)
            .chain(rest.iter().map(String::as_str))
            .collect(),
        crate::source_model::BindingPattern::Array { items, rest } => items
            .iter()
            .map(String::as_str)
            .chain(rest.iter().map(String::as_str))
            .collect(),
        crate::source_model::BindingPattern::Default { pattern, .. } => binding_names(pattern),
    }
}

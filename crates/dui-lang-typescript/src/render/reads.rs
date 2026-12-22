//! Lists what an expression reads from outside itself.

use dui_core::source_model as m;

pub(crate) fn push_direct_reads(expr: &m::Expr, reads: &mut Vec<m::Expr>) {
    let bound = std::collections::BTreeSet::new();
    push_direct_reads_in_scope(expr, &bound, reads);
}

pub(super) fn push_binding_pattern_names(
    pattern: &m::BindingPattern,
    bound: &mut std::collections::BTreeSet<String>,
) {
    match pattern {
        m::BindingPattern::Identifier { name } => {
            bound.insert(name.clone());
        }
        m::BindingPattern::Rest { name } => {
            bound.insert(name.clone());
        }
        m::BindingPattern::Object { properties, .. } => {
            bound.extend(properties.values().cloned());
        }
        m::BindingPattern::Array { items, rest } => {
            bound.extend(items.iter().cloned());
            bound.extend(rest.iter().cloned());
        }
        m::BindingPattern::Default { pattern, .. } => {
            push_binding_pattern_names(pattern, bound);
        }
    }
}

fn push_program_direct_reads(
    statements: &[m::ProgramStatement],
    bound: &std::collections::BTreeSet<String>,
    reads: &mut Vec<m::Expr>,
) {
    let mut scope = bound.clone();
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { pattern, value, .. } => {
                if let Some(value) = value {
                    push_direct_reads_in_scope(value, &scope, reads);
                }
                push_binding_pattern_names(pattern, &mut scope);
            }
            m::ProgramStatement::Assign { value, .. } => {
                push_direct_reads_in_scope(value, &scope, reads)
            }
            m::ProgramStatement::Evaluate { expression } => {
                push_direct_reads_in_scope(expression, &scope, reads)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                push_direct_reads_in_scope(condition, &scope, reads);
                push_program_direct_reads(consequent, &scope, reads);
                push_program_direct_reads(alternate, &scope, reads);
            }
            m::ProgramStatement::ForOf {
                pattern,
                source,
                body,
            } => {
                push_direct_reads_in_scope(source, &scope, reads);
                let mut inner = scope.clone();
                push_binding_pattern_names(pattern, &mut inner);
                push_program_direct_reads(body, &inner, reads);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                let mut inner = scope.clone();
                push_program_direct_reads(init, &inner, reads);
                for statement in init {
                    if let m::ProgramStatement::Declare { pattern, .. } = statement {
                        push_binding_pattern_names(pattern, &mut inner);
                    }
                }
                if let Some(condition) = condition {
                    push_direct_reads_in_scope(condition, &inner, reads);
                }
                push_program_direct_reads(update, &inner, reads);
                push_program_direct_reads(body, &inner, reads);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    push_direct_reads_in_scope(value, &scope, reads);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                push_direct_reads_in_scope(target, &scope, reads);
                for value in values {
                    push_direct_reads_in_scope(value, &scope, reads);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                push_direct_reads_in_scope(target, &scope, reads);
                push_direct_reads_in_scope(value, &scope, reads);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                push_direct_reads_in_scope(target, &scope, reads);
                push_direct_reads_in_scope(key, &scope, reads);
                push_direct_reads_in_scope(value, &scope, reads);
            }
        }
    }
}

/// Collect reads visible in the enclosing render scope. Parameters of a pure callback are
/// lexical inputs to that callback, not reads at the place where the callback value is used.
fn push_direct_reads_in_scope(
    expr: &m::Expr,
    bound: &std::collections::BTreeSet<String>,
    reads: &mut Vec<m::Expr>,
) {
    match expr {
        m::Expr::Slot { .. } | m::Expr::Item { .. } => {
            if !reads.contains(expr) {
                reads.push(expr.clone());
            }
        }
        m::Expr::Binding { name, .. } => {
            if !bound.contains(name) && !reads.contains(expr) {
                reads.push(expr.clone());
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            push_direct_reads_in_scope(object, bound, reads);
            push_direct_reads_in_scope(key, bound, reads);
        }
        m::Expr::Project {
            source,
            parameter,
            body,
        } => {
            push_direct_reads_in_scope(source, bound, reads);
            let mut inner = bound.clone();
            inner.insert(parameter.clone());
            push_direct_reads_in_scope(body, &inner, reads);
        }
        m::Expr::Entries { source } | m::Expr::MapPairs { source } => {
            push_direct_reads_in_scope(source, bound, reads);
        }
        m::Expr::Function { parameters, body } => {
            let mut inner = bound.clone();
            for parameter in parameters {
                push_binding_pattern_names(parameter, &mut inner);
            }
            push_direct_reads_in_scope(body, &inner, reads);
        }
        m::Expr::Program { statements } => {
            push_program_direct_reads(statements, bound, reads);
        }
        m::Expr::Call { callee, arguments } => {
            push_direct_reads_in_scope(callee, bound, reads);
            for argument in arguments {
                push_direct_reads_in_scope(argument, bound, reads);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                push_direct_reads_in_scope(argument, bound, reads);
            }
        }
        m::Expr::SelectRows { source, equals, .. } => {
            push_direct_reads_in_scope(source, bound, reads);
            push_direct_reads_in_scope(equals, bound, reads);
        }
        m::Expr::Array { items } => {
            for item in items {
                push_direct_reads_in_scope(item, bound, reads);
            }
        }
        m::Expr::Template { .. } | m::Expr::NodeValue { .. } => {}
        m::Expr::Object { properties } => {
            for value in properties.values() {
                push_direct_reads_in_scope(value, bound, reads);
            }
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            push_direct_reads_in_scope(condition, bound, reads);
            push_direct_reads_in_scope(consequent, bound, reads);
            push_direct_reads_in_scope(alternate, bound, reads);
        }
        m::Expr::Unary { value, .. } => push_direct_reads_in_scope(value, bound, reads),
        m::Expr::Binary { left, right, .. } => {
            push_direct_reads_in_scope(left, bound, reads);
            push_direct_reads_in_scope(right, bound, reads);
        }
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                push_direct_reads_in_scope(base, bound, reads);
            }
            for value in fields.values() {
                push_direct_reads_in_scope(value, bound, reads);
            }
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &registry_class.arguments {
                push_direct_reads_in_scope(argument, bound, reads);
            }
        }
        m::Expr::Opaque {
            reads: recorded, ..
        } => {
            for read in recorded {
                push_direct_reads_in_scope(read, bound, reads);
            }
        }
        m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::Undefined => {}
    }
}

pub(super) fn expr_has_bounded_object(expr: &m::Expr) -> bool {
    match expr {
        m::Expr::Object { .. } => true,
        m::Expr::Conditional {
            consequent,
            alternate,
            ..
        } => expr_has_bounded_object(consequent) || expr_has_bounded_object(alternate),
        _ => false,
    }
}

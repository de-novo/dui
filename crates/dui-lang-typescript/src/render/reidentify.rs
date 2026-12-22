//! Moves a rendered subtree under a new identifier prefix.

use dui_core::source_model as m;
use std::collections::BTreeMap;

/// Copying a delegated children template into another branch arm must copy its identifier
/// namespace too. Node values are templates rather than shared model nodes, and the validator
/// requires every materialized node id to be unique even when branch arms are exclusive.
fn reidentify_id(id: &mut String, old_prefix: &str, new_prefix: &str) {
    let matches_prefix = id == old_prefix
        || id
            .strip_prefix(old_prefix)
            .is_some_and(|rest| rest.starts_with('.'));
    if matches_prefix {
        let suffix = id[old_prefix.len()..].to_owned();
        *id = format!("{new_prefix}{suffix}");
    }
}

pub(super) fn reidentify_expr(expr: &mut m::Expr, old_prefix: &str, new_prefix: &str) {
    match expr {
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                reidentify_expr(base, old_prefix, new_prefix);
            }
            for value in fields.values_mut() {
                reidentify_expr(value, old_prefix, new_prefix);
            }
        }
        m::Expr::Item { list, .. } => reidentify_id(list, old_prefix, new_prefix),
        m::Expr::Array { items } => {
            for item in items {
                reidentify_expr(item, old_prefix, new_prefix);
            }
        }
        m::Expr::Project { source, body, .. } => {
            reidentify_expr(source, old_prefix, new_prefix);
            reidentify_expr(body, old_prefix, new_prefix);
        }
        m::Expr::SelectRows { source, equals, .. } => {
            reidentify_expr(source, old_prefix, new_prefix);
            reidentify_expr(equals, old_prefix, new_prefix);
        }
        m::Expr::MapPairs { source } | m::Expr::Entries { source } => {
            reidentify_expr(source, old_prefix, new_prefix);
        }
        m::Expr::Function { body, .. } => reidentify_expr(body, old_prefix, new_prefix),
        m::Expr::Program { statements } => {
            reidentify_program(statements, old_prefix, new_prefix);
        }
        m::Expr::Call { callee, arguments } => {
            reidentify_expr(callee, old_prefix, new_prefix);
            for argument in arguments {
                reidentify_expr(argument, old_prefix, new_prefix);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                reidentify_expr(argument, old_prefix, new_prefix);
            }
        }
        m::Expr::Template { node } | m::Expr::NodeValue { node } => {
            reidentify_node(node, old_prefix, new_prefix);
        }
        m::Expr::Object { properties } => {
            for value in properties.values_mut() {
                reidentify_expr(value, old_prefix, new_prefix);
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            reidentify_expr(object, old_prefix, new_prefix);
            reidentify_expr(key, old_prefix, new_prefix);
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            reidentify_expr(condition, old_prefix, new_prefix);
            reidentify_expr(consequent, old_prefix, new_prefix);
            reidentify_expr(alternate, old_prefix, new_prefix);
        }
        m::Expr::Unary { value, .. } => reidentify_expr(value, old_prefix, new_prefix),
        m::Expr::Binary { left, right, .. } => {
            reidentify_expr(left, old_prefix, new_prefix);
            reidentify_expr(right, old_prefix, new_prefix);
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &mut registry_class.arguments {
                reidentify_expr(argument, old_prefix, new_prefix);
            }
        }
        m::Expr::Opaque { reads, .. } => {
            for read in reads {
                reidentify_expr(read, old_prefix, new_prefix);
            }
        }
        m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Slot { .. }
        | m::Expr::Binding { .. }
        | m::Expr::Undefined => {}
    }
}

fn reidentify_program(statements: &mut [m::ProgramStatement], old_prefix: &str, new_prefix: &str) {
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { value, .. } => {
                if let Some(value) = value {
                    reidentify_expr(value, old_prefix, new_prefix);
                }
            }
            m::ProgramStatement::Assign { value, .. } => {
                reidentify_expr(value, old_prefix, new_prefix)
            }
            m::ProgramStatement::Evaluate { expression } => {
                reidentify_expr(expression, old_prefix, new_prefix)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                reidentify_expr(condition, old_prefix, new_prefix);
                reidentify_program(consequent, old_prefix, new_prefix);
                reidentify_program(alternate, old_prefix, new_prefix);
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                reidentify_expr(source, old_prefix, new_prefix);
                reidentify_program(body, old_prefix, new_prefix);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                reidentify_program(init, old_prefix, new_prefix);
                if let Some(condition) = condition {
                    reidentify_expr(condition, old_prefix, new_prefix);
                }
                reidentify_program(update, old_prefix, new_prefix);
                reidentify_program(body, old_prefix, new_prefix);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    reidentify_expr(value, old_prefix, new_prefix);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                reidentify_expr(target, old_prefix, new_prefix);
                for value in values {
                    reidentify_expr(value, old_prefix, new_prefix);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                reidentify_expr(target, old_prefix, new_prefix);
                reidentify_expr(value, old_prefix, new_prefix);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                reidentify_expr(target, old_prefix, new_prefix);
                reidentify_expr(key, old_prefix, new_prefix);
                reidentify_expr(value, old_prefix, new_prefix);
            }
        }
    }
}

fn reidentify_node(node: &mut m::Node, old_prefix: &str, new_prefix: &str) {
    match node {
        m::Node::Fragment(fragment) => {
            reidentify_id(&mut fragment.id, old_prefix, new_prefix);
            if let Some(provides) = &mut fragment.provides {
                reidentify_expr(&mut provides.value, old_prefix, new_prefix);
            }
            for child in &mut fragment.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Element(element) => {
            reidentify_id(&mut element.id, old_prefix, new_prefix);
            for source in &mut element.prop_sources {
                reidentify_expr(source, old_prefix, new_prefix);
            }
            for value in element.props.values_mut() {
                reidentify_expr(value, old_prefix, new_prefix);
            }
            for child in &mut element.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Layer(layer) => {
            reidentify_id(&mut layer.id, old_prefix, new_prefix);
            for child in &mut layer.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Instance(instance) => {
            reidentify_id(&mut instance.id, old_prefix, new_prefix);
            for source in &mut instance.prop_sources {
                reidentify_expr(source, old_prefix, new_prefix);
            }
            for value in instance.props.values_mut() {
                reidentify_expr(value, old_prefix, new_prefix);
            }
            for child in &mut instance.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Text(text) => {
            reidentify_id(&mut text.id, old_prefix, new_prefix);
            for part in &mut text.parts {
                reidentify_expr(part, old_prefix, new_prefix);
            }
        }
        m::Node::Branch(branch) => {
            reidentify_id(&mut branch.id, old_prefix, new_prefix);
            reidentify_expr(&mut branch.on, old_prefix, new_prefix);
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    reidentify_node(child, old_prefix, new_prefix);
                }
            }
        }
        m::Node::List(list) => {
            reidentify_id(&mut list.id, old_prefix, new_prefix);
            reidentify_expr(&mut list.source, old_prefix, new_prefix);
            if let Some(key) = &mut list.key {
                reidentify_expr(key, old_prefix, new_prefix);
            }
            for child in &mut list.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Outlet(outlet) => reidentify_id(&mut outlet.id, old_prefix, new_prefix),
        m::Node::RenderFunction(function) => {
            reidentify_id(&mut function.id, old_prefix, new_prefix);
            for child in &mut function.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Invoke(invoke) => {
            reidentify_id(&mut invoke.id, old_prefix, new_prefix);
            reidentify_expr(&mut invoke.callee, old_prefix, new_prefix);
            for argument in &mut invoke.arguments {
                reidentify_expr(argument, old_prefix, new_prefix);
            }
        }
        m::Node::CreateElement(create) => {
            reidentify_id(&mut create.id, old_prefix, new_prefix);
            reidentify_expr(&mut create.tag, old_prefix, new_prefix);
            for value in create.props.values_mut() {
                reidentify_expr(value, old_prefix, new_prefix);
            }
            for child in &mut create.children {
                reidentify_node(child, old_prefix, new_prefix);
            }
        }
        m::Node::Placeholder(placeholder) => {
            reidentify_id(&mut placeholder.id, old_prefix, new_prefix);
        }
    }
}

pub(super) fn reidentify_values(
    values: &mut BTreeMap<String, m::Expr>,
    old_prefix: &str,
    new_prefix: &str,
) {
    for value in values.values_mut() {
        reidentify_expr(value, old_prefix, new_prefix);
    }
}

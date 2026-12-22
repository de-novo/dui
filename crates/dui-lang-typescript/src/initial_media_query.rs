//! Initial values of React `useState` that are literal viewport media queries.
//! A dynamic query, an unsupported feature, or a shadowed binding stays opaque.
use super::{symbols::literal, syntax::File};
use crate::syntax::{children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

pub(super) fn media_expr_for_query(query: &str) -> m::Expr {
    if let Some(condition) = super::style::built::width_condition(query) {
        return m::Expr::ViewportMatches {
            min_width: condition.min_width,
            max_width: condition.max_width,
        };
    }
    m::Expr::ViewportMedia {
        query: query.to_owned(),
    }
}

/// Lower `useState(() => matchMedia("(max-width: 720px)").matches)` when the
/// callee is the unshadowed React binding and the query is a literal width.
pub(crate) fn lazy_initializer(
    file: &File,
    component: Ast<'_>,
    callee: Ast<'_>,
    initializer: Ast<'_>,
) -> Option<m::Expr> {
    if react_callee_shadowed(file, component, callee) {
        return None;
    }
    if !synchronous_parameterless(initializer) {
        return None;
    }
    let body = field(initializer, "body")?;
    let expr = returned_expression(body)?;
    media_expr(file, component, expr)
}

/// Lower a parameterless lazy initializer while preserving runtime reads as opaque
/// operands. Unlike the direct fast path above, media queries nested inside boolean
/// fallback logic still become viewport expressions; shadowing is checked at every leaf.
pub(super) fn initializer_expression(
    file: &File,
    component: Ast<'_>,
    slots: &[m::Slot],
    props_object: Option<&str>,
    callee: Ast<'_>,
    initializer: Ast<'_>,
) -> Option<m::Expr> {
    if react_callee_shadowed(file, component, callee) || !synchronous_parameterless(initializer) {
        return None;
    }
    let expression = returned_expression(field(initializer, "body")?)?;
    let lowered = lower_expression(file, component, slots, props_object, expression, 0);
    // This media-query lowering is narrower than the general pure initializer. When the
    // whole result is opaque, decline it so constructors and other bounded values can be
    // compiled by that general path instead of being swallowed here.
    if matches!(lowered, m::Expr::Opaque { .. }) {
        return None;
    }
    Some(lowered)
}

fn lower_expression(
    file: &File,
    component: Ast<'_>,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> m::Expr {
    let node = unwrap_expr(node);
    if let Some(host) = host_expr(file, component, node) {
        return host;
    }
    if node.kind() == "ternary_expression"
        && let (Some(condition), Some(consequence), Some(alternative)) = (
            field(node, "condition"),
            field(node, "consequence"),
            field(node, "alternative"),
        )
    {
        return m::Expr::Conditional {
            condition: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                condition,
                depth + 1,
            )),
            consequent: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                consequence,
                depth + 1,
            )),
            alternate: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                alternative,
                depth + 1,
            )),
        };
    }
    if node.kind() == "unary_expression"
        && file.name(node, "operator") == Some("!")
        && let Some(argument) = field(node, "argument")
    {
        return m::Expr::Unary {
            operator: "!".into(),
            value: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                argument,
                depth + 1,
            )),
        };
    }
    if node.kind() == "binary_expression"
        && let Some(operator) = file.name(node, "operator")
        && matches!(
            operator,
            "&&" | "||" | "??" | "+" | "===" | "!==" | ">" | ">=" | "<" | "<="
        )
        && let (Some(left), Some(right)) = (field(node, "left"), field(node, "right"))
    {
        return m::Expr::Binary {
            operator: operator.into(),
            left: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                left,
                depth + 1,
            )),
            right: Box::new(lower_expression(
                file,
                component,
                slots,
                props_object,
                right,
                depth + 1,
            )),
        };
    }
    super::derived_values::derived_expr(file, slots, props_object, node, depth).unwrap_or_else(
        || super::derived_values::unresolved_operand(file, slots, props_object, node, depth),
    )
}

fn react_callee_shadowed(file: &File, component: Ast<'_>, callee: Ast<'_>) -> bool {
    let callee = unwrap_expr(callee);
    let bound = if callee.kind() == "identifier" {
        file.text(callee)
    } else if callee.kind() == "member_expression"
        && field(callee, "optional_chain").is_none()
        && file.name(callee, "property") == Some("useState")
        && let Some(object) = field(callee, "object")
        && object.kind() == "identifier"
    {
        file.text(object)
    } else {
        return true;
    };
    locally_bound(file, component, callee, bound)
}

pub(super) fn returned_expression(body: Ast<'_>) -> Option<Ast<'_>> {
    let body = unwrap_expr(body);
    if body.kind() != "statement_block" {
        return Some(body);
    }
    let statements = children(body);
    let [statement] = statements.as_slice() else {
        return None;
    };
    if statement.kind() != "return_statement" {
        return None;
    }
    first(*statement).map(unwrap_expr)
}

pub(super) fn media_expr(file: &File, component: Ast<'_>, expr: Ast<'_>) -> Option<m::Expr> {
    let expr = unwrap_expr(expr);
    if expr.kind() != "member_expression" || field(expr, "optional_chain").is_some() {
        return None;
    }
    if file.name(expr, "property") != Some("matches") {
        return None;
    }
    let call = unwrap_expr(field(expr, "object")?);
    if call.kind() != "call_expression" {
        return None;
    }
    let function = unwrap_expr(field(call, "function")?);
    if !unshadowed_match_media(file, component, function) {
        return None;
    }
    let arguments = children(field(call, "arguments")?);
    let [query] = arguments.as_slice() else {
        return None;
    };
    let text = literal(file, *query)?.as_str()?.to_owned();
    Some(media_expr_for_query(&text))
}

pub(super) fn host_expr(file: &File, component: Ast<'_>, expr: Ast<'_>) -> Option<m::Expr> {
    if let Some(media) = media_expr(file, component, expr) {
        return Some(media);
    }
    if let Some(size) = viewport_size(file, component, expr) {
        return Some(size);
    }
    let expr = unwrap_expr(expr);
    if expr.kind() == "unary_expression"
        && file.name(expr, "operator") == Some("typeof")
        && field(expr, "argument").is_some_and(|argument| {
            argument.kind() == "identifier"
                && matches!(file.text(argument), "window" | "globalThis")
                && !global_hidden(file, component, argument, file.text(argument))
        })
    {
        return Some(m::Expr::Literal {
            value: "object".into(),
        });
    }
    None
}

fn viewport_size(file: &File, component: Ast<'_>, expr: Ast<'_>) -> Option<m::Expr> {
    let expr = unwrap_expr(expr);
    if expr.kind() != "member_expression" || field(expr, "optional_chain").is_some() {
        return None;
    }
    let property = file.name(expr, "property")?;
    let object = field(expr, "object")?;
    if object.kind() != "identifier" {
        return None;
    }
    let name = file.text(object);
    if !matches!(name, "window" | "globalThis") || global_hidden(file, component, object, name) {
        return None;
    }
    match property {
        "innerWidth" => Some(m::Expr::ViewportWidth),
        "innerHeight" => Some(m::Expr::ViewportHeight),
        _ => None,
    }
}

fn unshadowed_match_media(file: &File, component: Ast<'_>, function: Ast<'_>) -> bool {
    if function.kind() == "identifier" {
        return file.text(function) == "matchMedia"
            && !global_hidden(file, component, function, "matchMedia");
    }
    if function.kind() != "member_expression" || field(function, "optional_chain").is_some() {
        return false;
    }
    if file.name(function, "property") != Some("matchMedia") {
        return false;
    }
    let Some(object) = field(function, "object") else {
        return false;
    };
    if object.kind() != "identifier" {
        return false;
    }
    let name = file.text(object);
    matches!(name, "window" | "globalThis") && !global_hidden(file, component, object, name)
}

fn global_hidden(file: &File, component: Ast<'_>, site: Ast<'_>, name: &str) -> bool {
    file.bindings.contains_key(name)
        || module_binds(file, name)
        || locally_bound(file, component, site, name)
}

/// An async initializer's return value is a Promise, and any formal parameter,
/// including a nameless destructuring default, runs when React calls it.
pub(super) fn synchronous_parameterless(function: Ast<'_>) -> bool {
    if !matches!(function.kind(), "arrow_function" | "function_expression") || is_async(function) {
        return false;
    }
    if field(function, "parameter").is_some() {
        return false;
    }
    field(function, "parameters").is_none_or(|list| children(list).is_empty())
}

fn is_async(function: Ast<'_>) -> bool {
    let mut cursor = function.walk();
    function
        .children(&mut cursor)
        .any(|child| child.kind() == "async")
}

/// Top-level `const`/`function` bindings hide the global of the same name.
/// `File::declarations` is the module scope, the same list other lookups use.
fn module_binds(file: &File, name: &str) -> bool {
    file.declarations()
        .into_iter()
        .any(|node| declaration_name_binds(file, node, name))
}

fn declaration_name_binds(file: &File, node: Ast<'_>, name: &str) -> bool {
    if file.name(node, "name") == Some(name) {
        return true;
    }
    if node.kind() == "variable_declarator" {
        return field(node, "name")
            .is_some_and(|pattern| pattern_names(file, pattern).contains(name));
    }
    matches!(node.kind(), "lexical_declaration" | "variable_declaration")
        && declaration_binds(file, node, name)
}

/// A reference to an import must survive every enclosing function scope,
/// including function-scoped var declarations inside nested blocks.
pub(super) fn import_is_shadowed(file: &File, site: Ast<'_>, name: &str) -> bool {
    let mut start = site;
    let mut parent = site.parent();
    while let Some(scope) = parent {
        if is_function(scope) || scope.kind() == "program" {
            if locally_bound(file, scope, start, name) {
                return true;
            }
            start = scope;
        }
        parent = scope.parent();
    }
    module_binds(file, name)
}

fn locally_bound(file: &File, component: Ast<'_>, site: Ast<'_>, name: &str) -> bool {
    let mut current = site;
    loop {
        let Some(parent) = current.parent() else {
            return false;
        };
        if parent.kind() == "statement_block" && block_declares(file, parent, name) {
            return true;
        }
        if is_function(parent)
            && (parameter_names(file, parent).contains(name)
                || function_name_binds(file, parent, name))
        {
            return true;
        }
        if parent.kind() == "catch_clause" && catch_binds(file, parent, name) {
            return true;
        }
        if matches!(
            parent.kind(),
            "for_statement" | "for_in_statement" | "for_of_statement"
        ) && loop_binds(file, parent, name)
        {
            return true;
        }
        if parent == component {
            return hoisted_var(file, parent, name);
        }
        current = parent;
    }
}

fn is_function(node: Ast<'_>) -> bool {
    matches!(
        node.kind(),
        "arrow_function"
            | "function_expression"
            | "function_declaration"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
    )
}

fn function_name_binds(file: &File, function: Ast<'_>, name: &str) -> bool {
    matches!(
        function.kind(),
        "function_declaration" | "function_expression" | "generator_function_declaration"
    ) && file.name(function, "name") == Some(name)
}

fn block_declares(file: &File, block: Ast<'_>, name: &str) -> bool {
    children(block)
        .into_iter()
        .any(|statement| match statement.kind() {
            "lexical_declaration" | "variable_declaration" => {
                declaration_binds(file, statement, name)
            }
            "function_declaration" | "class_declaration" | "generator_function_declaration" => {
                file.name(statement, "name") == Some(name)
            }
            _ => false,
        })
}

fn declaration_binds(file: &File, statement: Ast<'_>, name: &str) -> bool {
    children(statement).into_iter().any(|declarator| {
        declarator.kind() == "variable_declarator"
            && field(declarator, "name")
                .is_some_and(|pattern| pattern_names(file, pattern).contains(name))
    })
}

fn catch_binds(file: &File, clause: Ast<'_>, name: &str) -> bool {
    field(clause, "parameter").is_some_and(|pattern| pattern_names(file, pattern).contains(name))
}

fn loop_binds(file: &File, statement: Ast<'_>, name: &str) -> bool {
    let Some(left) = field(statement, "left").or_else(|| field(statement, "initializer")) else {
        return false;
    };
    if left.kind() == "identifier" {
        return file.text(left) == name;
    }
    declaration_binds(file, left, name)
        || (left.kind() == "variable_declarator"
            && field(left, "name")
                .is_some_and(|pattern| pattern_names(file, pattern).contains(name)))
}

fn hoisted_var(file: &File, function: Ast<'_>, name: &str) -> bool {
    let Some(body) = field(function, "body") else {
        return false;
    };
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if is_function(node) && node != body {
            continue;
        }
        if node.kind() == "variable_declaration" && declaration_binds(file, node, name) {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

fn parameter_names(file: &File, function: Ast<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if let Some(parameter) = field(function, "parameter") {
        names.extend(pattern_names(file, parameter));
    }
    if let Some(list) = field(function, "parameters") {
        for parameter in children(list) {
            let pattern = field(parameter, "pattern").unwrap_or(parameter);
            names.extend(pattern_names(file, pattern));
        }
    }
    names
}

fn pattern_names(file: &File, pattern: Ast<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut pending = vec![pattern];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                names.insert(file.text(node).to_owned());
            }
            "assignment_pattern" | "object_assignment_pattern" => {
                if let Some(left) = field(node, "left") {
                    pending.push(left);
                }
            }
            "pair_pattern" => {
                if let Some(value) = field(node, "value") {
                    pending.push(value);
                }
            }
            "rest_pattern" | "object_pattern" | "array_pattern" => pending.extend(children(node)),
            _ => {}
        }
    }
    names
}

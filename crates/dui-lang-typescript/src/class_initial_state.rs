//! Authored initial state of a React class.
//!
//! One class field, or one unconditional constructor assignment, of a closed
//! literal record is the initial `state`. A later `setState` or error lifecycle
//! method is not executed. A second initializer, a conditional constructor
//! write, a field or index write through `this.state`, a mutation or call that
//! can change an object or array alias, or a value that depends on props or
//! another fallback stays unknown.

use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(crate) fn initial_slot(
    file: &File,
    render: Ast<'_>,
    component_id: &str,
    existing: &[m::Slot],
) -> Option<m::Slot> {
    if existing.iter().any(|slot| slot.name == "state") {
        return None;
    }
    let (value, location) = proven_record(file, render)?;
    Some(m::Slot {
        id: format!("{component_id}.state"),
        name: "state".into(),
        kind: m::SlotKind::Local,
        ty: crate::unknown(),
        optional: false,
        initial: Some(m::Expr::Literal { value }),
        first_visit: None,
        measurement: None,
        static_asset: None,
        source: None,
        origin: m::Origin::Syntax,
        location,
    })
}

/// Static field path under a proven record.
///
/// The first key must exist on the record. A further key is kept when the
/// proven value is not itself a closed object or array, so a later override can
/// supply it. Evaluation of a missing key stays unknown. A key absent from a
/// closed object is not invented.
pub(crate) fn field_path(record: &Value, keys: &[&str]) -> Option<Vec<String>> {
    let mut current = record;
    let mut path = Vec::with_capacity(keys.len());
    let mut past_closed = false;
    for key in keys {
        if past_closed {
            path.push((*key).to_owned());
            continue;
        }
        if let Some(next) = current.get(*key) {
            path.push((*key).to_owned());
            current = next;
            continue;
        }
        if current.is_object() || current.is_array() {
            return None;
        }
        path.push((*key).to_owned());
        past_closed = true;
    }
    Some(path)
}

fn proven_record(file: &File, render: Ast<'_>) -> Option<(Value, m::Location)> {
    let class = render
        .parent()
        .filter(|body| body.kind() == "class_body")?
        .parent()
        .filter(|class| class.kind() == "class_declaration")?;
    let body = field(class, "body")?;
    let field_init = match instance_field(file, body) {
        Ok(node) => node,
        Err(()) => return None,
    };
    let constructor_init = match constructor_assignment(file, body) {
        Ok(node) => node,
        Err(()) => return None,
    };
    let (value_node, locals) = match (field_init, constructor_init) {
        (Some(node), None) => (node, module_locals(file)),
        (None, Some(node)) => (node, constructor_locals(file, body, node)),
        _ => return None,
    };
    let value = closed_value(file, value_node, &locals, 0)?;
    value.as_object()?;
    Some((value, file.loc(value_node)))
}

/// `Ok(None)` is no field initializer. `Err` is more than one `state` field.
fn instance_field<'a>(file: &File, body: Ast<'a>) -> Result<Option<Ast<'a>>, ()> {
    let mut found = None;
    for child in children(body) {
        if !matches!(
            child.kind(),
            "public_field_definition" | "property_definition"
        ) || file.name(child, "name") != Some("state")
            || has_keyword(child, "static")
        {
            continue;
        }
        let Some(value) = field(child, "value") else {
            continue;
        };
        if found.replace(value).is_some() {
            return Err(());
        }
    }
    Ok(found)
}

/// `Ok(None)` is no constructor assignment. `Err` is a competing or conditional write.
fn constructor_assignment<'a>(file: &File, class_body: Ast<'a>) -> Result<Option<Ast<'a>>, ()> {
    let Some(constructor) = children(class_body).into_iter().find(|method| {
        method.kind() == "method_definition"
            && file.name(*method, "name") == Some("constructor")
            && !has_keyword(*method, "static")
    }) else {
        return Ok(None);
    };
    let body = field(constructor, "body").ok_or(())?;
    let mut assignment = None;
    for statement in children(body) {
        if let Some(expression) = statement_expression(statement) {
            if is_set_state(file, expression) {
                return Err(());
            }
            if let Some(right) = state_assignment(file, expression) {
                if assignment.replace(right).is_some() || subtree_writes_state(file, right) {
                    return Err(());
                }
                continue;
            }
        }
        if subtree_writes_state(file, statement) {
            return Err(());
        }
    }
    Ok(assignment)
}

fn statement_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    (statement.kind() == "expression_statement").then(|| first(statement).map(unwrap_expr))?
}

fn state_assignment<'a>(file: &File, expression: Ast<'a>) -> Option<Ast<'a>> {
    let expression = unwrap_expr(expression);
    if expression.kind() != "assignment_expression" {
        return None;
    }
    is_this_state(file, field(expression, "left")?).then(|| field(expression, "right"))?
}

fn is_this_state(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "member_expression"
        && file.name(node, "property") == Some("state")
        && field(node, "object").is_some_and(|object| unwrap_expr(object).kind() == "this")
}

fn is_set_state(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "call_expression"
        && field(node, "function").is_some_and(|function| {
            function.kind() == "member_expression"
                && file.name(function, "property") == Some("setState")
                && field(function, "object")
                    .is_some_and(|object| unwrap_expr(object).kind() == "this")
        })
}

fn subtree_writes_state(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    if is_set_state(file, node) || writes_this_state(file, node) {
        return true;
    }
    children(node)
        .into_iter()
        .any(|child| subtree_writes_state(file, child))
}

/// `this.state`, `this.state.field`, `this.state[key]`, and `this["state"]`.
/// A dynamic index directly on `this` can name `state`, so it counts as a write.
fn writes_this_state(file: &File, node: Ast<'_>) -> bool {
    write_target(file, node).is_some_and(|target| chain_is_this_state(file, target))
}

fn write_target<'a>(file: &File, node: Ast<'a>) -> Option<Ast<'a>> {
    let node = unwrap_expr(node);
    match node.kind() {
        "assignment_expression" | "augmented_assignment_expression" => field(node, "left"),
        "update_expression" => field(node, "argument"),
        "unary_expression" if file.name(node, "operator") == Some("delete") => {
            field(node, "argument")
        }
        _ => None,
    }
}

fn chain_is_this_state(file: &File, node: Ast<'_>) -> bool {
    let mut node = unwrap_expr(node);
    loop {
        node = unwrap_expr(node);
        let Some(object) = field(node, "object") else {
            return false;
        };
        let object = unwrap_expr(object);
        match node.kind() {
            "member_expression" => {
                if object.kind() == "this" {
                    return file.name(node, "property") == Some("state");
                }
                node = object;
            }
            "subscript_expression" => {
                if object.kind() == "this" {
                    return match field(node, "index").and_then(|index| static_key(file, index)) {
                        Some(key) => key == "state",
                        None => true,
                    };
                }
                node = object;
            }
            _ => return false,
        }
    }
}

/// A literal index. An identifier is dynamic: `this[key]` can name `state`.
fn static_key(file: &File, node: Ast<'_>) -> Option<String> {
    let node = unwrap_expr(node);
    match node.kind() {
        "string" => js_string(file.text(node)),
        "number" => Some(file.text(node).to_owned()),
        _ => None,
    }
}

fn js_string(text: &str) -> Option<String> {
    if text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'') && !text.contains('\\') {
        return Some(text[1..text.len() - 1].to_owned());
    }
    serde_json::from_str(text).ok()
}

fn has_keyword(node: Ast<'_>, keyword: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .any(|child| child.kind() == keyword)
}

fn is_const(declarator: Ast<'_>) -> bool {
    declarator
        .parent()
        .and_then(|declaration| declaration.child(0))
        .is_some_and(|keyword| keyword.kind() == "const")
}

fn module_locals(file: &File) -> BTreeMap<String, Value> {
    let mut locals = BTreeMap::new();
    for declaration in file.declarations() {
        if declaration.kind() != "variable_declarator" || !is_const(declaration) {
            continue;
        }
        let Some(pattern) = field(declaration, "name") else {
            continue;
        };
        if pattern.kind() != "identifier" || reassigned(file, file.text(pattern)) {
            continue;
        }
        let Some(value) = field(declaration, "value") else {
            continue;
        };
        if let Some(value) = closed_value(file, value, &locals, 0) {
            locals.insert(file.text(pattern).to_owned(), value);
        }
    }
    locals
}

fn constructor_locals(
    file: &File,
    class_body: Ast<'_>,
    assignment: Ast<'_>,
) -> BTreeMap<String, Value> {
    let mut locals = module_locals(file);
    let Some(constructor) = children(class_body).into_iter().find(|method| {
        method.kind() == "method_definition" && file.name(*method, "name") == Some("constructor")
    }) else {
        return locals;
    };
    let Some(body) = field(constructor, "body") else {
        return locals;
    };
    for statement in children(body) {
        if statement.end_byte() > assignment.start_byte() {
            break;
        }
        if statement.kind() != "lexical_declaration" {
            continue;
        }
        for declarator in children(statement) {
            if !is_const(declarator) {
                continue;
            }
            let Some(pattern) = field(declarator, "name") else {
                continue;
            };
            if pattern.kind() != "identifier" || reassigned(file, file.text(pattern)) {
                continue;
            }
            let Some(value) = field(declarator, "value") else {
                continue;
            };
            if let Some(value) = closed_value(file, value, &locals, 0) {
                locals.insert(file.text(pattern).to_owned(), value);
            }
        }
    }
    locals
}

fn reassigned(file: &File, name: &str) -> bool {
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind() == "assignment_expression"
            && field(node, "left")
                .is_some_and(|left| left.kind() == "identifier" && file.text(left) == name)
        {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

fn closed_value(
    file: &File,
    node: Ast<'_>,
    locals: &BTreeMap<String, Value>,
    depth: usize,
) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_expr(node);
    match node.kind() {
        "null" => Some(Value::Null),
        "true" => Some(Value::Bool(true)),
        "false" => Some(Value::Bool(false)),
        "number" | "string" => js_literal(file.text(node)),
        "identifier" | "shorthand_property_identifier" => {
            let name = file.text(node);
            let value = locals.get(name)?.clone();
            if contains_container(&value) && !alias_is_stable(file, name) {
                return None;
            }
            Some(value)
        }
        "array" => {
            let mut items = Vec::new();
            for child in children(node) {
                items.push(closed_value(file, child, locals, depth + 1)?);
            }
            Some(Value::Array(items))
        }
        "object" => {
            let mut object = serde_json::Map::new();
            for child in children(node) {
                if child.kind() != "pair" && child.kind() != "shorthand_property_identifier" {
                    return None;
                }
                if child.kind() == "shorthand_property_identifier" {
                    let key = file.text(child);
                    object.insert(
                        key.to_owned(),
                        closed_value(file, child, locals, depth + 1)?,
                    );
                    continue;
                }
                let key = object_key(file, field(child, "key")?)?;
                let value = closed_value(file, field(child, "value")?, locals, depth + 1)?;
                object.insert(key, value);
            }
            Some(Value::Object(object))
        }
        _ => None,
    }
}

fn js_literal(text: &str) -> Option<Value> {
    if text.starts_with('\'') {
        return js_string(text).map(Value::String);
    }
    serde_json::from_str(text).ok()
}

fn contains_container(value: &Value) -> bool {
    match value {
        Value::Object(_) | Value::Array(_) => true,
        _ => false,
    }
}

/// An object or array alias is stable only when no write, method call, argument,
/// or second binding can change it. A primitive alias is copied by value.
fn alias_is_stable(file: &File, name: &str) -> bool {
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if alias_mutated(file, node, name) || alias_escaped(file, node, name) {
            return false;
        }
        pending.extend(children(node));
    }
    true
}

fn alias_mutated(file: &File, node: Ast<'_>, name: &str) -> bool {
    write_target(file, node).is_some_and(|target| chain_root_is(file, target, name))
}

fn alias_escaped(file: &File, node: Ast<'_>, name: &str) -> bool {
    let node = unwrap_expr(node);
    if node.kind() == "call_expression" {
        if field(node, "function").is_some_and(|function| chain_root_is(file, function, name)) {
            return true;
        }
        if field(node, "arguments").is_some_and(|arguments| {
            children(arguments)
                .into_iter()
                .any(|argument| chain_root_is(file, argument, name))
        }) {
            return true;
        }
    }
    if node.kind() == "variable_declarator" {
        let declares_self = field(node, "name")
            .is_some_and(|pattern| pattern.kind() == "identifier" && file.text(pattern) == name);
        if !declares_self && field(node, "value").is_some_and(|value| mentions(file, value, name)) {
            return true;
        }
    }
    if matches!(
        node.kind(),
        "assignment_expression" | "augmented_assignment_expression"
    ) {
        let Some(left) = field(node, "left") else {
            return false;
        };
        let left = unwrap_expr(left);
        let snapshot = left.kind() == "member_expression"
            && file.name(left, "property") == Some("state")
            && field(left, "object").is_some_and(|object| unwrap_expr(object).kind() == "this");
        if !snapshot && field(node, "right").is_some_and(|right| mentions(file, right, name)) {
            return true;
        }
    }
    false
}

fn chain_root_is(file: &File, node: Ast<'_>, name: &str) -> bool {
    let mut node = unwrap_expr(node);
    loop {
        node = unwrap_expr(node);
        if matches!(node.kind(), "member_expression" | "subscript_expression") {
            let Some(object) = field(node, "object") else {
                return false;
            };
            node = object;
            continue;
        }
        return (node.kind() == "identifier" || node.kind() == "shorthand_property_identifier")
            && file.text(node) == name;
    }
}

fn mentions(file: &File, node: Ast<'_>, name: &str) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        let node = unwrap_expr(node);
        if (node.kind() == "identifier" || node.kind() == "shorthand_property_identifier")
            && file.text(node) == name
        {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

fn object_key(file: &File, key: Ast<'_>) -> Option<String> {
    let key = unwrap_expr(key);
    match key.kind() {
        "property_identifier" | "identifier" => Some(file.text(key).to_owned()),
        "string" => js_string(file.text(key)),
        "number" => Some(file.text(key).to_owned()),
        _ => None,
    }
}

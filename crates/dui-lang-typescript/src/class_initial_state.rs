//! Authored initial state of a React class.
//!
//! One class field, or one unconditional constructor assignment, of a closed
//! literal record is the initial `state`. A later `setState` or error lifecycle
//! method is not executed. A second initializer, a conditional constructor
//! write, or a value that depends on props or another fallback stays unknown.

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
                if assignment.replace(right).is_some() {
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
    if is_set_state(file, node) || state_assignment(file, node).is_some() {
        return true;
    }
    children(node)
        .into_iter()
        .any(|child| subtree_writes_state(file, child))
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
        "number" | "string" => serde_json::from_str(file.text(node)).ok(),
        "identifier" => locals.get(file.text(node)).cloned(),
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
                    object.insert(key.to_owned(), locals.get(key)?.clone());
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

fn object_key(file: &File, key: Ast<'_>) -> Option<String> {
    let key = unwrap_expr(key);
    match key.kind() {
        "property_identifier" | "identifier" => Some(file.text(key).to_owned()),
        "string" => serde_json::from_str(file.text(key)).ok(),
        "number" => Some(file.text(key).to_owned()),
        _ => None,
    }
}

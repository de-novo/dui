//! Bounded first-render values of project functions over module state.
//!
//! The proof never runs code. It reads only module-level `let`/`const` initializers,
//! treats `new Set/Map/WeakSet/WeakMap()` with no arguments as empty collections, and
//! evaluates a small expression subset whose result is fixed before the first render.
//! Assignments inside project functions are not followed: by the product definition of
//! the first-visit layer they can happen only after that render. A top-level write to a
//! binding makes its value unproven.
use super::{
    render,
    symbols::{Files, symbol},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use serde_json::{Map as JsonMap, Value as Json};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
    EmptySet,
    EmptyMap,
}

fn json_value(value: Json) -> Option<Value> {
    match value {
        Json::Null => Some(Value::Null),
        Json::Bool(value) => Some(Value::Bool(value)),
        Json::Number(value) => value.as_f64().map(Value::Number),
        Json::String(value) => Some(Value::String(value)),
        Json::Array(items) => items
            .into_iter()
            .map(json_value)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        Json::Object(fields) => {
            let mut out = BTreeMap::new();
            for (key, value) in fields {
                out.insert(key, json_value(value)?);
            }
            Some(Value::Object(out))
        }
    }
}

fn to_json(value: &Value) -> Option<Json> {
    match value {
        Value::Undefined | Value::EmptySet | Value::EmptyMap => None,
        Value::Null => Some(Json::Null),
        Value::Bool(value) => Some(Json::Bool(*value)),
        Value::Number(value) => serde_json::Number::from_f64(*value).map(Json::Number),
        Value::String(value) => Some(Json::String(value.clone())),
        Value::Array(items) => items
            .iter()
            .map(to_json)
            .collect::<Option<Vec<_>>>()
            .map(Json::Array),
        Value::Object(fields) => {
            let mut out = JsonMap::new();
            for (key, value) in fields {
                out.insert(key.clone(), to_json(value)?);
            }
            Some(Json::Object(out))
        }
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Undefined | Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => *value != 0.0 && !value.is_nan(),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) | Value::EmptySet | Value::EmptyMap => true,
    }
}

fn nullish(value: &Value) -> bool {
    matches!(value, Value::Undefined | Value::Null)
}

fn scalar_equal(left: &Value, right: &Value) -> Option<bool> {
    match (left, right) {
        (Value::Undefined, Value::Undefined) => Some(true),
        (Value::Null, Value::Null) => Some(true),
        (Value::Bool(left), Value::Bool(right)) => Some(left == right),
        (Value::Number(left), Value::Number(right)) => Some(left == right),
        (Value::String(left), Value::String(right)) => Some(left == right),
        _ => None,
    }
}

fn strict_equal(left: &Value, right: &Value) -> Option<bool> {
    scalar_equal(left, right).or(match (left, right) {
        // Empty collections have identity in JavaScript. Two separately constructed
        // values are never the same object; without identity tracking no other object
        // equality is a source fact.
        (Value::EmptySet, Value::EmptySet) | (Value::EmptyMap, Value::EmptyMap) => Some(false),
        (Value::Object(_), Value::Object(_)) | (Value::Array(_), Value::Array(_)) => None,
        (Value::Undefined, _)
        | (Value::Null, _)
        | (Value::Bool(_), _)
        | (Value::Number(_), _)
        | (Value::String(_), _)
        | (_, Value::Undefined)
        | (_, Value::Null)
        | (_, Value::Bool(_))
        | (_, Value::Number(_))
        | (_, Value::String(_)) => Some(false),
        _ => None,
    })
}

fn loose_equal(left: &Value, right: &Value) -> Option<bool> {
    if nullish(left) || nullish(right) {
        return Some(nullish(left) && nullish(right));
    }
    scalar_equal(left, right)
}

fn root_name<'a>(file: &'a File, mut node: Ast<'a>) -> Option<&'a str> {
    loop {
        node = unwrap_expr(node);
        if node.kind() == "identifier" {
            return Some(file.text(node));
        }
        if node.kind() == "member_expression" && field(node, "optional_chain").is_none() {
            node = field(node, "object")?;
        } else {
            return None;
        }
    }
}

fn direct_top_level_write(file: &File, wanted: &str) -> bool {
    fn contains_write(file: &File, node: Ast<'_>, wanted: &str) -> bool {
        if matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "class_declaration"
        ) {
            return false;
        }
        if matches!(
            node.kind(),
            "assignment_expression" | "augmented_assignment_expression" | "update_expression"
        ) && field(node, "left")
            .and_then(|left| root_name(file, left))
            .is_some_and(|name| name == wanted)
        {
            return true;
        }
        children(node)
            .into_iter()
            .any(|child| contains_write(file, child, wanted))
    }
    children(file.tree.root_node())
        .into_iter()
        .any(|node| contains_write(file, node, wanted))
}

fn empty_collection(file: &File, node: Ast<'_>) -> Option<Value> {
    let node = unwrap_expr(node);
    if node.kind() != "new_expression" || !children(field(node, "arguments")?).is_empty() {
        return None;
    }
    match file.name(node, "constructor")? {
        "Set" | "WeakSet" => Some(Value::EmptySet),
        "Map" | "WeakMap" => Some(Value::EmptyMap),
        _ => None,
    }
}

fn module_variable(files: &Files, file: &File, name: &str, depth: usize) -> Option<Value> {
    if depth > 10 {
        return None;
    }
    let (owner, export) = symbol(files, file, name)?;
    let declaration = owner
        .declarations()
        .into_iter()
        .find(|node| owner.name(*node, "name") == Some(export))?;
    if declaration.kind() != "variable_declarator" || direct_top_level_write(owner, export) {
        return None;
    }
    Evaluator::new(files, owner).field(declaration, "value", depth + 1)
}

fn object_member(object: &Value, key: &str) -> Option<Value> {
    match object {
        Value::Object(fields) => Some(fields.get(key).cloned().unwrap_or(Value::Undefined)),
        Value::EmptySet | Value::EmptyMap if key == "size" => Some(Value::Number(0.0)),
        _ => None,
    }
}

fn eval_function_body(files: &Files, file: &File, body: Ast<'_>, depth: usize) -> Option<Value> {
    let mut scope = Evaluator::new(files, file);
    let body = unwrap_expr(body);
    if body.kind() != "statement_block" {
        return scope.eval(body, depth + 1);
    }
    let statements = children(body);
    for (index, statement) in statements.iter().enumerate() {
        match statement.kind() {
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(*statement) {
                    let pattern = field(declarator, "name")?;
                    if pattern.kind() != "identifier" {
                        return None;
                    }
                    let value = scope.field(declarator, "value", depth + 1)?;
                    scope.locals.insert(file.text(pattern).to_owned(), value);
                }
            }
            "return_statement" if index + 1 == statements.len() => {
                return scope.eval(first(*statement)?, depth + 1);
            }
            _ => return None,
        }
    }
    Some(Value::Undefined)
}

fn eval_project_function(files: &Files, file: &File, name: &str, depth: usize) -> Option<Value> {
    if depth > 10 {
        return None;
    }
    let (owner, export) = symbol(files, file, name)?;
    let declaration = owner
        .declarations()
        .into_iter()
        .find(|node| owner.name(*node, "name") == Some(export))?;
    if declaration.kind() == "function_declaration" {
        if field(declaration, "parameters").is_some_and(|p| !children(p).is_empty()) {
            return None;
        }
        return eval_function_body(files, owner, field(declaration, "body")?, depth + 1);
    }
    if declaration.kind() == "variable_declarator" {
        let function = unwrap_expr(field(declaration, "value")?);
        if matches!(function.kind(), "arrow_function" | "function_expression")
            && field(function, "parameters").is_some_and(|p| children(p).is_empty())
        {
            return eval_function_body(files, owner, field(function, "body")?, depth + 1);
        }
    }
    None
}

/// Evaluates expressions of one function scope as they are at the first render.
struct Evaluator<'a> {
    files: &'a Files,
    file: &'a File,
    locals: BTreeMap<String, Value>,
}

impl<'a> Evaluator<'a> {
    fn new(files: &'a Files, file: &'a File) -> Self {
        Self {
            files,
            file,
            locals: BTreeMap::new(),
        }
    }

    fn field(&self, node: Ast<'_>, name: &str, depth: usize) -> Option<Value> {
        self.eval(field(node, name)?, depth)
    }

    fn eval(&self, node: Ast<'_>, depth: usize) -> Option<Value> {
        if depth > 12 {
            return None;
        }
        let node = unwrap_expr(node);
        if let Some(value) = render::static_literal(self.file, node).and_then(json_value) {
            return Some(value);
        }
        let next = depth + 1;
        match node.kind() {
            "undefined" => Some(Value::Undefined),
            "identifier" if self.file.text(node) == "undefined" => Some(Value::Undefined),
            "identifier" | "shorthand_property_identifier" => {
                let name = self.file.text(node);
                if let Some(value) = self.locals.get(name) {
                    return Some(value.clone());
                }
                module_variable(self.files, self.file, name, next)
            }
            "array" => children(node)
                .into_iter()
                .map(|child| {
                    if child.kind() == "spread_element" {
                        return None;
                    }
                    self.eval(child, next)
                })
                .collect::<Option<Vec<_>>>()
                .map(Value::Array),
            "object" => self.object(node, next),
            "new_expression" => empty_collection(self.file, node),
            "member_expression" if field(node, "optional_chain").is_none() => {
                let object = self.field(node, "object", next)?;
                object_member(&object, self.file.name(node, "property")?)
            }
            "call_expression" => self.call(node, next),
            "unary_expression" if self.file.name(node, "operator") == Some("!") => {
                let value = self.field(node, "argument", next)?;
                Some(Value::Bool(!truthy(&value)))
            }
            "binary_expression" => self.binary(node, next),
            "ternary_expression" => {
                let chosen = if truthy(&self.field(node, "condition", next)?) {
                    "consequence"
                } else {
                    "alternative"
                };
                self.field(node, chosen, next)
            }
            _ => None,
        }
    }

    fn object(&self, object: Ast<'_>, depth: usize) -> Option<Value> {
        let mut out = BTreeMap::new();
        for child in children(object) {
            let (key, value) = match child.kind() {
                "pair" => (
                    render::object_key(self.file, field(child, "key")?)?,
                    self.field(child, "value", depth)?,
                ),
                "shorthand_property_identifier" => {
                    (self.file.text(child).to_owned(), self.eval(child, depth)?)
                }
                _ => return None,
            };
            out.insert(key, value);
        }
        Some(Value::Object(out))
    }

    fn call(&self, call: Ast<'_>, depth: usize) -> Option<Value> {
        let arguments = children(field(call, "arguments")?);
        let function = unwrap_expr(field(call, "function")?);
        if function.kind() == "member_expression" && field(function, "optional_chain").is_none() {
            let receiver = self.field(function, "object", depth)?;
            let property = self.file.name(function, "property")?;
            let [key] = arguments.as_slice() else {
                return None;
            };
            let found = match (receiver, property) {
                (Value::EmptySet | Value::EmptyMap, "has") => Value::Bool(false),
                (Value::EmptyMap, "get") => Value::Undefined,
                _ => return None,
            };
            self.eval(*key, depth)?;
            return Some(found);
        }
        if function.kind() != "identifier" || !arguments.is_empty() {
            return None;
        }
        eval_project_function(self.files, self.file, self.file.text(function), depth)
    }

    fn binary(&self, node: Ast<'_>, depth: usize) -> Option<Value> {
        let operator = self.file.name(node, "operator")?;
        let left = self.field(node, "left", depth)?;
        let keeps_left = match operator {
            "&&" => !truthy(&left),
            "||" => truthy(&left),
            "??" => !nullish(&left),
            _ => false,
        };
        if keeps_left {
            return Some(left);
        }
        let right = self.field(node, "right", depth)?;
        match operator {
            "&&" | "||" | "??" => Some(right),
            "===" => strict_equal(&left, &right).map(Value::Bool),
            "!==" => strict_equal(&left, &right).map(|value| Value::Bool(!value)),
            "==" => loose_equal(&left, &right).map(Value::Bool),
            "!=" => loose_equal(&left, &right).map(|value| Value::Bool(!value)),
            ">" | ">=" | "<" | "<=" => {
                let (Value::Number(left), Value::Number(right)) = (&left, &right) else {
                    return None;
                };
                Some(Value::Bool(match operator {
                    ">" => left > right,
                    ">=" => left >= right,
                    "<" => left < right,
                    _ => left <= right,
                }))
            }
            _ => None,
        }
    }
}

/// Prove the first-render value of a zero-argument project function call.
fn first_visit_call(files: &Files, file: &File, call: Ast<'_>) -> Option<Json> {
    if call.kind() != "call_expression" || !children(field(call, "arguments")?).is_empty() {
        return None;
    }
    let function = unwrap_expr(field(call, "function")?);
    if function.kind() != "identifier" {
        return None;
    }
    let value = eval_project_function(files, file, file.text(function), 0)?;
    to_json(&value)
}

fn type_of(value: &Json) -> m::TypeRef {
    match value {
        Json::Bool(_) => m::TypeRef::Boolean,
        Json::String(_) => m::TypeRef::String,
        Json::Number(_) => m::TypeRef::Number,
        Json::Array(_) => m::TypeRef::Array {
            item: Box::new(m::TypeRef::Unknown { text: None }),
        },
        Json::Object(_) | Json::Null => m::TypeRef::Unknown { text: None },
    }
}

/// External slots for direct render-time calls whose first-render value is proven.
/// Nested function boundaries are not entered: a callback can run after the first visit.
pub(super) fn render_call_slots(
    files: &Files,
    file: &File,
    component: Ast<'_>,
    id: &str,
) -> Vec<m::Slot> {
    let Some(body) = field(component, "body") else {
        return Vec::new();
    };
    let mut pending = vec![body];
    let mut calls = Vec::new();
    while let Some(node) = pending.pop() {
        if node != body
            && matches!(
                node.kind(),
                "arrow_function" | "function_expression" | "function_declaration"
            )
        {
            continue;
        }
        if node.kind() == "call_expression" {
            calls.push(node);
        }
        pending.extend(children(node));
    }
    calls.sort_by_key(|node| node.start_byte());
    calls.dedup_by_key(|node| node.start_byte());
    let mut out = Vec::new();
    for call in calls {
        let Some(value) = first_visit_call(files, file, call) else {
            continue;
        };
        let base = unwrap_expr(field(call, "function").unwrap_or(call));
        let base = file
            .text(base)
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
            .collect::<String>();
        let name = format!("$firstVisit:{}:{}", base, call.start_byte());
        out.push(m::Slot {
            id: format!("{id}.{name}"),
            name,
            kind: m::SlotKind::External,
            ty: type_of(&value),
            optional: false,
            initial: None,
            first_visit: Some(m::Expr::Literal { value }),
            measurement: None,
            source: Some(file.text(call).into()),
            origin: m::Origin::Syntax,
            location: file.loc(call),
        });
    }
    out
}

/// Match the exact call node that produced a first-visit slot. The byte range prevents
/// identical source text in a later callback from sharing that first-render proof.
pub(crate) fn call_slot<'a>(
    slots: &'a [m::Slot],
    file: &File,
    call: Ast<'_>,
) -> Option<&'a m::Slot> {
    if call.kind() != "call_expression" {
        return None;
    }
    slots.iter().find(|slot| {
        slot.name.starts_with("$firstVisit:")
            && slot.location.start == call.start_byte() as u32
            && slot.location.end == call.end_byte() as u32
            && slot.source.as_deref() == Some(file.text(call))
    })
}

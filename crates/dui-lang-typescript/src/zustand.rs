//! Bounded first-visit proof for zustand store selector reads.
//!
//! The versioned rule is written from zustand's public documentation: `create` returns a
//! React hook whose selector reads current state, and `persist` hydrates stored data into
//! the current state. On the product-defined first visit persisted storage is empty, so an
//! uncustomized synchronous persist store starts from its source initial state; with
//! `skipHydration` it starts there regardless of storage. No package or project code runs.
use super::{
    Files, children, field, initial_media_query, literal, m, registry_package::RegistryPackages,
    render, symbol, unwrap_expr,
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

fn imported(file: &super::File, node: Ast<'_>, module: &str, export: &str) -> bool {
    node.kind() == "identifier"
        && file
            .bindings
            .get(file.text(node))
            .is_some_and(|(m, e)| m == module && e == export)
}

fn arguments(node: Ast<'_>) -> Vec<Ast<'_>> {
    field(node, "arguments").map(children).unwrap_or_default()
}

fn create_initializer<'a>(file: &'a super::File, node: Ast<'a>) -> Option<Ast<'a>> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let function = unwrap_expr(field(node, "function")?);
    let args = arguments(node);
    if imported(file, function, "zustand", "create") {
        let [initializer] = args.as_slice() else {
            return None;
        };
        return Some(*initializer);
    }
    // TypeScript usage commonly curries the generic call: create<T>()(initializer).
    if function.kind() != "call_expression" || !arguments(function).is_empty() {
        return None;
    }
    let inner = unwrap_expr(field(function, "function")?);
    if !imported(file, inner, "zustand", "create") {
        return None;
    }
    let [initializer] = args.as_slice() else {
        return None;
    };
    Some(*initializer)
}

fn static_string(file: &super::File, node: Ast<'_>) -> Option<String> {
    literal(file, node)?.as_str().map(str::to_owned)
}

fn persist_options_allow_initial(file: &super::File, options: Ast<'_>) -> bool {
    let options = unwrap_expr(options);
    if options.kind() != "object" {
        return false;
    }
    let mut name = false;
    let mut skip = false;
    for item in children(options) {
        if item.kind() == "spread_element" {
            return false;
        }
        let owned;
        let key = if item.kind() == "method_definition" {
            file.name(item, "name")
        } else {
            owned = field(item, "key").and_then(|key| render::object_key(file, key));
            owned.as_deref()
        };
        let Some(key) = key else { return false };
        match key {
            "skipHydration" => {
                skip = field(item, "value")
                    .and_then(|value| literal(file, value))
                    .is_some_and(|value| value == Value::Bool(true));
            }
            "name" => {
                name = field(item, "value")
                    .and_then(|value| static_string(file, value))
                    .is_some_and(|value| !value.is_empty());
            }
            // partialize and version affect writes or stored-value compatibility. They do not
            // create a value when first-visit storage is empty.
            "partialize" | "version" => {}
            // Custom hydration, storage, merge or migration behavior is outside the versioned rule.
            _ if skip => {}
            _ => return false,
        }
    }
    skip || name
}

fn state_creator<'a>(file: &'a super::File, node: Ast<'a>) -> Option<Ast<'a>> {
    let node = unwrap_expr(node);
    if node.kind() == "call_expression"
        && imported(
            file,
            unwrap_expr(field(node, "function")?),
            "zustand/middleware",
            "persist",
        )
    {
        let args = arguments(node);
        let [creator, options] = args.as_slice() else {
            return None;
        };
        if !persist_options_allow_initial(file, *options) {
            return None;
        }
        return Some(*creator);
    }
    Some(node)
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn lookup_json(value: &Value, key: &str) -> Option<Value> {
    value.as_object()?.get(key).cloned()
}

fn path_lookup(mut value: Value, path: &[String]) -> Option<Value> {
    for key in path {
        value = lookup_json(&value, key)?;
    }
    Some(value)
}

fn object_key(item: Ast<'_>, file: &super::File) -> Option<String> {
    if item.kind() == "shorthand_property_identifier" {
        return Some(file.text(item).into());
    }
    if item.kind() == "method_definition" {
        return file.name(item, "name").map(str::to_owned);
    }
    field(item, "key").and_then(|key| render::object_key(file, key))
}

fn eval_json(
    files: &Files,
    file: &super::File,
    node: Ast<'_>,
    state: &BTreeMap<String, Option<Value>>,
    state_param: Option<&str>,
    depth: usize,
) -> Option<Value> {
    if depth > 16 {
        return None;
    }
    let node = unwrap_expr(node);
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    match node.kind() {
        "identifier" | "shorthand_property_identifier" => {
            let name = file.text(node);
            if Some(name) == state_param {
                let mut object = Map::new();
                for (key, value) in state {
                    object.insert(key.clone(), value.clone()?);
                }
                return Some(Value::Object(object));
            }
            let (target, export) = symbol(files, file, name)?;
            let declaration = target
                .declarations()
                .into_iter()
                .find(|node| target.name(*node, "name") == Some(export))?;
            if declaration.kind() != "variable_declarator" {
                return None;
            }
            eval_json(
                files,
                target,
                field(declaration, "value")?,
                state,
                state_param,
                depth + 1,
            )
        }
        "member_expression" | "subscript_expression" => {
            let mut parts = Vec::new();
            let mut cursor = node;
            while matches!(cursor.kind(), "member_expression" | "subscript_expression") {
                let key = if cursor.kind() == "member_expression" {
                    file.name(cursor, "property")?.to_owned()
                } else {
                    literal(file, field(cursor, "index")?)?
                        .as_str()
                        .map(str::to_owned)?
                };
                parts.push(key);
                cursor = unwrap_expr(field(cursor, "object")?);
            }
            parts.reverse();
            if cursor.kind() == "identifier" && Some(file.text(cursor)) == state_param {
                let (first_key, rest) = parts.split_first()?;
                return path_lookup(state.get(first_key)?.clone()?, rest);
            }
            if cursor.kind() != "identifier" && cursor.kind() != "shorthand_property_identifier" {
                return None;
            }
            let object = eval_json(files, file, cursor, state, state_param, depth + 1)?;
            path_lookup(object, &parts)
        }
        "object" => {
            let mut out = Map::new();
            for item in children(node) {
                if item.kind() == "spread_element" {
                    return None;
                }
                let key = object_key(item, file)?;
                let value = if item.kind() == "shorthand_property_identifier" {
                    eval_json(files, file, item, state, state_param, depth + 1)?
                } else if item.kind() == "pair" {
                    eval_json(
                        files,
                        file,
                        field(item, "value")?,
                        state,
                        state_param,
                        depth + 1,
                    )?
                } else {
                    return None;
                };
                out.insert(key, value);
            }
            Some(Value::Object(out))
        }
        "array" => {
            let mut out = Vec::new();
            for item in children(node) {
                if item.kind() == "spread_element" {
                    return None;
                }
                out.push(eval_json(files, file, item, state, state_param, depth + 1)?);
            }
            Some(Value::Array(out))
        }
        "ternary_expression" => {
            let condition = eval_json(
                files,
                file,
                field(node, "condition")?,
                state,
                state_param,
                depth + 1,
            )?;
            let branch = if truthy(&condition) {
                field(node, "consequence")?
            } else {
                field(node, "alternative")?
            };
            eval_json(files, file, branch, state, state_param, depth + 1)
        }
        "unary_expression" if file.name(node, "operator") == Some("!") => {
            let value = eval_json(
                files,
                file,
                field(node, "argument")?,
                state,
                state_param,
                depth + 1,
            )?;
            Some(Value::Bool(!truthy(&value)))
        }
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            let left = eval_json(
                files,
                file,
                field(node, "left")?,
                state,
                state_param,
                depth + 1,
            )?;
            match operator {
                "===" => Some(Value::Bool(
                    left == eval_json(
                        files,
                        file,
                        field(node, "right")?,
                        state,
                        state_param,
                        depth + 1,
                    )?,
                )),
                "!==" => Some(Value::Bool(
                    left != eval_json(
                        files,
                        file,
                        field(node, "right")?,
                        state,
                        state_param,
                        depth + 1,
                    )?,
                )),
                "&&" if truthy(&left) => eval_json(
                    files,
                    file,
                    field(node, "right")?,
                    state,
                    state_param,
                    depth + 1,
                ),
                "&&" => Some(left),
                "||" if truthy(&left) => Some(left),
                "||" => eval_json(
                    files,
                    file,
                    field(node, "right")?,
                    state,
                    state_param,
                    depth + 1,
                ),
                "??" if !left.is_null() => Some(left),
                "??" => eval_json(
                    files,
                    file,
                    field(node, "right")?,
                    state,
                    state_param,
                    depth + 1,
                ),
                _ => None,
            }
        }
        _ => None,
    }
}

fn object_state(
    files: &Files,
    file: &super::File,
    object: Ast<'_>,
) -> Option<BTreeMap<String, Option<Value>>> {
    if unwrap_expr(object).kind() != "object" {
        return None;
    }
    let mut out = BTreeMap::new();
    for item in children(unwrap_expr(object)) {
        if item.kind() == "spread_element" {
            // A later open spread can override every earlier own key. A leading spread is
            // safely superseded by the own keys written after it.
            out.clear();
            continue;
        }
        let Some(key) = object_key(item, file) else {
            out.clear();
            continue;
        };
        let value = if item.kind() == "shorthand_property_identifier" {
            eval_json(files, file, item, &BTreeMap::new(), None, 0)
        } else if item.kind() == "pair" {
            field(item, "value")
                .and_then(|value| eval_json(files, file, value, &BTreeMap::new(), None, 0))
        } else {
            None
        };
        out.insert(key, value);
    }
    Some(out)
}

fn parameter(function: Ast<'_>, file: &super::File) -> Option<String> {
    if let Some(parameter) = field(function, "parameter") {
        return (parameter.kind() == "identifier").then(|| file.text(parameter).into());
    }
    let parameters = children(field(function, "parameters")?);
    let [parameter] = parameters.as_slice() else {
        return None;
    };
    let pattern = field(*parameter, "pattern").unwrap_or(*parameter);
    (pattern.kind() == "identifier" && field(*parameter, "value").is_none())
        .then(|| file.text(pattern).into())
}

fn selector_function<'a>(
    files: &'a Files,
    file: &'a super::File,
    node: Ast<'a>,
    depth: usize,
    seen: &mut BTreeSet<String>,
) -> Option<(Ast<'a>, &'a super::File)> {
    if depth > 6 {
        return None;
    }
    let node = unwrap_expr(node);
    if matches!(node.kind(), "arrow_function" | "function_expression") {
        return Some((node, file));
    }
    if node.kind() != "identifier" || !seen.insert(file.text(node).into()) {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(node))?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() == "function_declaration" {
        return Some((declaration, target));
    }
    if declaration.kind() == "variable_declarator" {
        return selector_function(files, target, field(declaration, "value")?, depth + 1, seen);
    }
    None
}

fn selected_value(
    files: &Files,
    file: &super::File,
    selector: Option<Ast<'_>>,
    state: &BTreeMap<String, Option<Value>>,
) -> Option<Value> {
    let Some(selector) = selector else {
        let mut object = Map::new();
        for (key, value) in state {
            object.insert(key.clone(), value.clone()?);
        }
        return Some(Value::Object(object));
    };
    let (function, owner) = selector_function(files, file, selector, 0, &mut BTreeSet::new())?;
    let param = parameter(function, owner)?;
    let body = initial_media_query::returned_expression(field(function, "body")?)?;
    eval_json(files, owner, body, state, Some(&param), 0)
}

/// Prove a zustand hook selector's first-visit value. The installed-package rule is checked
/// in the file that declares the store hook, since that is the file importing zustand.
pub(super) fn first_visit_expr(
    files: &Files,
    file: &super::File,
    call: Ast<'_>,
    registry: &RegistryPackages,
) -> Option<m::Expr> {
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = unwrap_expr(field(call, "function")?);
    if callee.kind() != "identifier" {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(callee))?;
    if !registry.zustand_create_rule(&target.path) {
        return None;
    }
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() != "variable_declarator" {
        return None;
    }
    let initializer = create_initializer(target, field(declaration, "value")?)?;
    let creator = state_creator(target, initializer)?;
    if !matches!(
        unwrap_expr(creator).kind(),
        "arrow_function" | "function_expression"
    ) {
        return None;
    }
    let body = initial_media_query::returned_expression(field(unwrap_expr(creator), "body")?)?;
    let state = object_state(files, target, body)?;
    let args = arguments(call);
    if args.len() > 1 {
        return None;
    }
    let value = selected_value(files, file, args.first().copied(), &state)?;
    Some(m::Expr::Literal { value })
}

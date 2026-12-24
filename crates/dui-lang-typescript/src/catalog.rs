//! Resolve a pure catalog lookup to a literal only when the locale, namespace, key, and JSON
//! module are all closed source facts. A parameter, dynamic specifier, missing key, or
//! interpolation stays unresolved. Nothing here supplies fallback copy.

use super::{
    symbols::{Files, literal, symbol},
    syntax::{File, JsonModule, children, field, first, unwrap_expr},
};
use crate::render::object_key;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

const DEPTH_LIMIT: usize = 24;

#[derive(Clone)]
struct Closed {
    value: Value,
    from_json: bool,
    indexes: usize,
}

pub(super) struct Bound<'a> {
    pub(super) property: Option<String>,
    pub(super) init: Ast<'a>,
}

pub(crate) fn lookup(files: &Files, file: &File, call: Ast<'_>) -> Option<Value> {
    let call = unwrap_expr(call);
    if call.kind() != "call_expression" {
        return None;
    }
    let key = call_key(file, call)?;
    let function_name = field(call, "function")?;
    if function_name.kind() != "identifier" {
        return None;
    }
    let name = file.text(function_name);
    let bound = nearest_binding(file, call, name)?;
    let init = unwrap_expr(bound.init);
    if bound.property.is_none() && matches!(init.kind(), "arrow_function" | "function_expression") {
        let env = function_env(file, init, module_env(file))?;
        return lookup_key(file, init, &env, &key);
    }
    let property = bound.property?;
    if init.kind() != "call_expression" {
        return None;
    }
    let callee = field(init, "function")?;
    if callee.kind() != "identifier" {
        return None;
    }
    let (owner, hook) = function_named(files, file, file.text(callee))?;
    let mut env = module_env(owner);
    env = bind_params(file, owner, init, hook, env)?;
    let env = function_env(owner, hook, env)?;
    let returned = returned_expr(owner, hook)?;
    let translator = object_property(owner, returned, &property)?;
    if !matches!(translator.kind(), "arrow_function" | "function_expression") {
        return None;
    }
    lookup_key(owner, translator, &env, &key)
}

fn lookup_key(
    file: &File,
    function: Ast<'_>,
    env: &BTreeMap<String, Closed>,
    key: &str,
) -> Option<Value> {
    let names = param_list(file, function)?;
    let [key_name] = names.as_slice() else {
        return None;
    };
    let body = returned_expr(file, function)?;
    if body.kind() != "subscript_expression" {
        return None;
    }
    let index = unwrap_expr(field(body, "index")?);
    if index.kind() != "identifier" || file.text(index) != *key_name {
        return None;
    }
    let object = eval_closed(file, field(body, "object")?, env, 0)?;
    if !object.from_json || object.indexes < 2 {
        return None;
    }
    let text = object.value.get(key)?.as_str()?;
    if text.contains('{') || text.contains('}') {
        return None;
    }
    Some(Value::String(text.to_owned()))
}

fn call_key(file: &File, call: Ast<'_>) -> Option<String> {
    let args = children(field(call, "arguments")?);
    if args.len() != 1 {
        return None;
    }
    literal(file, unwrap_expr(args[0]))?
        .as_str()
        .map(str::to_owned)
}

fn function_named<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
) -> Option<(&'a File, Ast<'a>)> {
    if let Some(node) = local_function(file, name) {
        return Some((file, node));
    }
    let (target, export) = symbol(files, file, name)?;
    local_function(target, export).map(|node| (target, node))
}

pub(super) fn local_function<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    for declaration in file.declarations() {
        if declaration.kind() == "function_declaration"
            && file.name(declaration, "name") == Some(name)
        {
            return Some(declaration);
        }
        if declaration.kind() == "variable_declarator"
            && file.name(declaration, "name") == Some(name)
            && let Some(value) = field(declaration, "value")
        {
            let value = unwrap_expr(value);
            if matches!(value.kind(), "arrow_function" | "function_expression") {
                return Some(value);
            }
        }
    }
    None
}

pub(super) fn hook_binding<'a>(
    file: &'a File,
    call: Ast<'a>,
    name: &str,
) -> Option<(String, Ast<'a>)> {
    let bound = nearest_binding(file, call, name)?;
    let init = unwrap_expr(bound.init);
    (init.kind() == "call_expression").then_some((bound.property?, init))
}

pub(super) fn nearest_binding<'a>(file: &'a File, at: Ast<'a>, name: &str) -> Option<Bound<'a>> {
    let mut cursor = at;
    while let Some(parent) = cursor.parent() {
        if parent.kind() == "statement_block" || parent.kind() == "program" {
            let mut found = None;
            for statement in children(parent) {
                if statement.start_byte() >= at.start_byte() {
                    break;
                }
                if let Some(bound) = const_binds(file, statement, name) {
                    found = Some(bound);
                }
            }
            if let Some(bound) = found {
                return Some(bound);
            }
        }
        cursor = parent;
    }
    None
}

fn const_binds<'a>(file: &'a File, statement: Ast<'a>, name: &str) -> Option<Bound<'a>> {
    if !is_const(statement) {
        return None;
    }
    for declaration in children(statement) {
        if declaration.kind() != "variable_declarator" {
            continue;
        }
        let pattern = field(declaration, "name")?;
        let init = field(declaration, "value")?;
        if pattern.kind() == "identifier" && file.text(pattern) == name {
            return Some(Bound {
                property: None,
                init,
            });
        }
        if pattern.kind() == "object_pattern" {
            for (property, local) in pattern_names(file, pattern) {
                if local == name {
                    return Some(Bound {
                        property: Some(property),
                        init,
                    });
                }
            }
        }
    }
    None
}

fn pattern_names(file: &File, pattern: Ast<'_>) -> Vec<(String, String)> {
    children(pattern)
        .into_iter()
        .filter_map(|binding| match binding.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(binding).to_owned();
                Some((name.clone(), name))
            }
            "pair_pattern" => {
                let property = field(binding, "key").and_then(|key| object_key(file, key))?;
                let value = field(binding, "value")?;
                if matches!(
                    value.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) {
                    Some((property, file.text(value).to_owned()))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

fn is_const(statement: Ast<'_>) -> bool {
    statement.kind() == "lexical_declaration"
        && statement
            .child(0)
            .is_some_and(|token| token.kind() == "const")
}

fn env_before(file: &File, at: Ast<'_>) -> BTreeMap<String, Closed> {
    let mut blocks = Vec::new();
    let mut cursor = at;
    while let Some(parent) = cursor.parent() {
        if parent.kind() == "statement_block" || parent.kind() == "program" {
            blocks.push(parent);
        }
        cursor = parent;
    }
    blocks.reverse();
    let mut env = BTreeMap::new();
    for block in blocks {
        for statement in children(block) {
            if statement.start_byte() >= at.start_byte() {
                break;
            }
            bind_const_statement(file, statement, &mut env);
        }
    }
    env
}

fn module_env(file: &File) -> BTreeMap<String, Closed> {
    let mut env = BTreeMap::new();
    for statement in children(file.tree.root_node()) {
        bind_const_statement(file, statement, &mut env);
    }
    env
}

fn function_env(
    file: &File,
    function: Ast<'_>,
    mut env: BTreeMap<String, Closed>,
) -> Option<BTreeMap<String, Closed>> {
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return Some(env);
    }
    for statement in children(body) {
        if statement.kind() == "return_statement" {
            break;
        }
        if !is_const(statement) {
            return None;
        }
        bind_const_statement(file, statement, &mut env);
    }
    Some(env)
}

fn bind_const_statement(file: &File, statement: Ast<'_>, env: &mut BTreeMap<String, Closed>) {
    if !is_const(statement) {
        return;
    }
    for declaration in children(statement) {
        if declaration.kind() != "variable_declarator" {
            continue;
        }
        let Some(pattern) = field(declaration, "name") else {
            continue;
        };
        if pattern.kind() != "identifier" {
            continue;
        }
        let Some(init) = field(declaration, "value") else {
            continue;
        };
        if let Some(value) = eval_closed(file, init, env, 0) {
            env.insert(file.text(pattern).to_owned(), value);
        }
    }
}

fn bind_params(
    caller: &File,
    owner: &File,
    call: Ast<'_>,
    hook: Ast<'_>,
    mut env: BTreeMap<String, Closed>,
) -> Option<BTreeMap<String, Closed>> {
    let names = param_list(owner, hook)?;
    let args = children(field(call, "arguments")?);
    if names.len() != args.len() {
        return None;
    }
    let caller_env = env_before(caller, call);
    for (name, argument) in names.iter().zip(args) {
        let value = eval_closed(caller, argument, &caller_env, 0)?;
        env.insert((*name).to_owned(), value);
    }
    Some(env)
}

fn param_list<'a>(file: &'a File, function: Ast<'a>) -> Option<Vec<&'a str>> {
    if let Some(parameter) = field(function, "parameter") {
        let parameter = unwrap_expr(parameter);
        if parameter.kind() != "identifier" {
            return None;
        }
        return Some(vec![file.text(parameter)]);
    }
    let Some(parameters) = field(function, "parameters") else {
        return Some(Vec::new());
    };
    let mut names = Vec::new();
    for parameter in children(parameters) {
        if parameter.kind() != "required_parameter" {
            return None;
        }
        let pattern = field(parameter, "pattern")?;
        if pattern.kind() != "identifier" {
            return None;
        }
        names.push(file.text(pattern));
    }
    Some(names)
}

fn returned_expr<'a>(file: &'a File, function: Ast<'a>) -> Option<Ast<'a>> {
    let _ = file;
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return Some(unwrap_expr(body));
    }
    let mut found = None;
    for statement in children(body) {
        if statement.kind() != "return_statement" {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = first(statement).map(unwrap_expr);
    }
    found
}

fn object_property<'a>(file: &'a File, object: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    if object.kind() != "object" {
        return None;
    }
    let mut found = None;
    for child in children(object) {
        if child.kind() != "pair" {
            return None;
        }
        let key = object_key(file, field(child, "key")?)?;
        if key == name {
            if found.is_some() {
                return None;
            }
            found = Some(unwrap_expr(field(child, "value")?));
        }
    }
    found
}

fn eval_closed(
    file: &File,
    node: Ast<'_>,
    env: &BTreeMap<String, Closed>,
    depth: usize,
) -> Option<Closed> {
    if depth >= DEPTH_LIMIT {
        return None;
    }
    let node = strip(unwrap_expr(node));
    if let Some(value) = literal(file, node) {
        return Some(Closed {
            value,
            from_json: false,
            indexes: 0,
        });
    }
    match node.kind() {
        "identifier" | "shorthand_property_identifier" => {
            let name = file.text(node);
            if let Some(found) = env.get(name) {
                return Some(found.clone());
            }
            json_closed(file.json_modules.get(name)?)
        }
        "member_expression" => {
            let object = eval_closed(file, field(node, "object")?, env, depth + 1)?;
            let property = file.name(node, "property")?;
            Some(Closed {
                value: object.value.get(property)?.clone(),
                from_json: object.from_json,
                indexes: object.indexes + 1,
            })
        }
        "subscript_expression" => {
            let object = eval_closed(file, field(node, "object")?, env, depth + 1)?;
            let index = eval_closed(file, field(node, "index")?, env, depth + 1)?;
            let key = index.value.as_str()?;
            Some(Closed {
                value: object.value.get(key)?.clone(),
                from_json: object.from_json,
                indexes: object.indexes + 1,
            })
        }
        "object" => {
            let mut map = Map::new();
            let mut from_json = false;
            for child in children(node) {
                if child.kind() != "pair" {
                    return None;
                }
                let key = object_key(file, field(child, "key")?).or_else(|| {
                    let key = field(child, "key")?;
                    if key.kind() != "computed_property_name" {
                        return None;
                    }
                    eval_closed(file, first(key)?, env, depth + 1)?
                        .value
                        .as_str()
                        .map(str::to_owned)
                })?;
                let value = eval_closed(file, field(child, "value")?, env, depth + 1)?;
                from_json |= value.from_json;
                map.insert(key, value.value);
            }
            Some(Closed {
                value: Value::Object(map),
                from_json,
                indexes: 0,
            })
        }
        "call_expression" => {
            let function = field(node, "function")?;
            if function.kind() != "identifier"
                || file.text(function) != "require"
                || env.contains_key("require")
            {
                return None;
            }
            let argument = field(node, "arguments").and_then(first)?;
            if children(field(node, "arguments")?).len() != 1 {
                return None;
            }
            let request = literal(file, unwrap_expr(argument))?.as_str()?.to_owned();
            json_closed(file.json_modules.get(&format!("require:{request}"))?)
        }
        _ => None,
    }
}

fn json_closed(module: &JsonModule) -> Option<Closed> {
    Some(Closed {
        value: module.value.clone(),
        from_json: true,
        indexes: 0,
    })
}

fn strip(mut node: Ast<'_>) -> Ast<'_> {
    while matches!(node.kind(), "as_expression" | "satisfies_expression") {
        let Some(child) = first(node) else {
            break;
        };
        node = child;
    }
    node
}

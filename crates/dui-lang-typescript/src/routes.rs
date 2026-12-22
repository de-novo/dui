//! React Router object routes and statically declared navigation triggers.
//!
//! This module reads syntax only. It evaluates a deliberately small constant-expression
//! subset (literals, templates, object properties, and simple arrow functions) so route
//! configuration files can be read without running project code.
use crate::{
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_STATIC_DEPTH: usize = 24;

#[derive(Clone, Debug, PartialEq)]
enum StaticValue {
    String(String),
    Bool(bool),
    Number(f64),
    Null,
    Undefined,
    Unknown,
}

impl StaticValue {
    fn truthy(&self) -> Option<bool> {
        match self {
            Self::String(value) => Some(!value.is_empty()),
            Self::Bool(value) => Some(*value),
            Self::Number(value) => Some(*value != 0.0),
            Self::Null | Self::Undefined => Some(false),
            Self::Unknown => None,
        }
    }

    fn js_string(&self) -> Option<String> {
        match self {
            Self::String(value) => Some(value.clone()),
            Self::Bool(value) => Some(value.to_string()),
            Self::Number(value) => {
                if value.fract() == 0.0 {
                    Some(format!("{}", *value as i64))
                } else {
                    Some(value.to_string())
                }
            }
            Self::Null => Some("null".into()),
            Self::Undefined => Some("undefined".into()),
            Self::Unknown => None,
        }
    }
}

fn unwrap_static(mut n: Ast<'_>) -> Ast<'_> {
    loop {
        let next = match n.kind() {
            "parenthesized_expression"
            | "jsx_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "await_expression" => first(n),
            _ => None,
        };
        let Some(child) = next else {
            return n;
        };
        n = child;
    }
}

fn descendants<'a>(root: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        out.push(node);
        let mut nested = children(node);
        nested.reverse();
        pending.extend(nested);
    }
    out
}

fn static_value(value: Value) -> StaticValue {
    match value {
        Value::String(value) => StaticValue::String(value),
        Value::Bool(value) => StaticValue::Bool(value),
        Value::Number(value) => value
            .as_f64()
            .map(StaticValue::Number)
            .unwrap_or(StaticValue::Unknown),
        Value::Null => StaticValue::Null,
        _ => StaticValue::Unknown,
    }
}

fn declaration_expression<'a>(file: &'a File, declaration: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    if file.name(declaration, "name") != Some(name) {
        return None;
    }
    match declaration.kind() {
        "variable_declarator" => field(declaration, "value"),
        "function_declaration" => Some(declaration),
        _ => None,
    }
}

fn statement_declarations(statement: Ast<'_>) -> Vec<Ast<'_>> {
    let declaration = if statement.kind() == "export_statement" {
        field(statement, "declaration")
    } else {
        Some(statement)
    };
    declaration
        .map(|declaration| {
            if matches!(
                declaration.kind(),
                "lexical_declaration" | "ambient_declaration"
            ) {
                children(declaration)
            } else {
                vec![declaration]
            }
        })
        .unwrap_or_default()
}

fn scoped_expression<'a>(file: &'a File, at: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut scope = at.parent();
    while let Some(node) = scope {
        if matches!(node.kind(), "statement_block" | "program") {
            for statement in children(node) {
                for declaration in statement_declarations(statement) {
                    let temporal_dead_zone = declaration.kind() == "variable_declarator"
                        && declaration.start_byte() > at.start_byte();
                    if temporal_dead_zone {
                        continue;
                    }
                    if let Some(expression) = declaration_expression(file, declaration, name) {
                        return Some(expression);
                    }
                }
            }
        }
        scope = node.parent();
    }
    None
}

fn top_level_expression<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations()
        .into_iter()
        .find_map(|declaration| declaration_expression(file, declaration, name))
}

fn identifier_expression_located<'a>(
    files: &'a Files,
    file: &'a File,
    at: Ast<'a>,
    name: &str,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    if let Some(expression) = scoped_expression(file, at, name) {
        return Some((file, expression));
    }
    let (module, exported) = file.bindings.get(name)?;
    let target = files.get(module)?;
    let local = target.exported(exported)?;
    top_level_expression(target, local).map(|expression| (target.as_ref(), expression))
}

fn object_value<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(object).into_iter().find_map(|child| {
        if child.kind() != "pair" {
            return None;
        }
        let name = field(child, "key").map(|key_node| {
            let text = file.text(key_node);
            text.strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                .unwrap_or(text)
                .to_owned()
        })?;
        (name == key)
            .then_some(child)
            .and_then(|pair| field(pair, "value"))
    })
}

fn member_parts(file: &File, node: Ast<'_>) -> Option<(String, Vec<String>)> {
    let mut object = node;
    let mut parts = Vec::new();
    while object.kind() == "member_expression" {
        if file.text(object).contains("?.") {
            return None;
        }
        parts.push(file.name(object, "property")?.to_owned());
        object = field(object, "object")?;
    }
    if object.kind() != "identifier" {
        return None;
    }
    parts.reverse();
    Some((file.text(object).to_owned(), parts))
}

fn resolve_object_path<'a>(
    files: &'a Files,
    file: &'a File,
    at: Ast<'a>,
    base: &str,
    parts: &[String],
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    let (mut owner, mut expression) =
        identifier_expression_located(files, file, at, base, depth + 1)?;
    for part in parts {
        let mut target = unwrap_static(expression);
        if target.kind() == "identifier" {
            let (next_owner, next_expression) =
                identifier_expression_located(files, owner, target, owner.text(target), depth + 1)?;
            owner = next_owner;
            target = unwrap_static(next_expression);
        }
        if target.kind() != "object" {
            return None;
        }
        expression = object_value(owner, target, part)?;
    }
    Some((owner, expression))
}

fn parameter_name(file: &File, parameter: Ast<'_>) -> Option<String> {
    field(parameter, "name")
        .filter(|name| name.kind() == "identifier")
        .or_else(|| {
            children(parameter)
                .into_iter()
                .find(|child| child.kind() == "identifier")
        })
        .map(|name| file.text(name).to_owned())
}

type StaticEnv = BTreeMap<String, StaticValue>;

fn eval_function_call<'a>(
    files: &'a Files,
    file: &'a File,
    call_file: &'a File,
    function: Ast<'a>,
    arguments: Option<Ast<'a>>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let argument_values: Vec<StaticValue> = arguments
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .map(|argument| eval_node(files, call_file, argument, env, depth + 1))
        .collect();
    let mut local = env.clone();
    let mut index = 0;
    if let Some(parameter) = field(function, "parameter")
        && let Some(name) = parameter_name(file, parameter)
    {
        local.insert(
            name,
            argument_values
                .first()
                .cloned()
                .unwrap_or(StaticValue::Undefined),
        );
    }
    if let Some(parameters) = field(function, "parameters") {
        for parameter in children(parameters).into_iter().filter(|parameter| {
            matches!(
                parameter.kind(),
                "required_parameter" | "optional_parameter"
            )
        }) {
            if let Some(name) = parameter_name(file, parameter) {
                local.insert(
                    name,
                    argument_values
                        .get(index)
                        .cloned()
                        .unwrap_or(StaticValue::Undefined),
                );
            }
            index += 1;
        }
    }
    let Some(body) = field(function, "body") else {
        return StaticValue::Unknown;
    };
    if body.kind() == "statement_block" {
        let statements = children(body);
        let returns: Vec<_> = statements
            .iter()
            .filter(|statement| statement.kind() == "return_statement")
            .collect();
        if returns.len() != 1 {
            return StaticValue::Unknown;
        }
        return first(*returns[0])
            .map(|expression| eval_node(files, file, expression, &local, depth + 1))
            .unwrap_or(StaticValue::Undefined);
    }
    eval_node(files, file, body, &local, depth + 1)
}

fn eval_call(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let Some(function_node) = field(node, "function").map(unwrap_static) else {
        return StaticValue::Unknown;
    };
    let function = match function_node.kind() {
        "member_expression" => {
            let Some((base, parts)) = member_parts(file, function_node) else {
                return StaticValue::Unknown;
            };
            resolve_object_path(files, file, function_node, &base, &parts, depth + 1)
        }
        "identifier" => identifier_expression_located(
            files,
            file,
            function_node,
            file.text(function_node),
            depth + 1,
        ),
        _ => None,
    };
    let Some((owner, function)) = function else {
        return StaticValue::Unknown;
    };
    let function = unwrap_static(function);
    if matches!(
        function.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        eval_function_call(
            files,
            owner,
            file,
            function,
            field(node, "arguments"),
            env,
            depth + 1,
        )
    } else {
        StaticValue::Unknown
    }
}

fn eval_member(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let Some((base, parts)) = member_parts(file, node) else {
        return StaticValue::Unknown;
    };
    resolve_object_path(files, file, node, &base, &parts, depth + 1)
        .map(|(owner, expression)| eval_node(files, owner, expression, env, depth + 1))
        .unwrap_or(StaticValue::Unknown)
}

fn eval_identifier(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    let name = file.text(node);
    if let Some(value) = env.get(name) {
        return value.clone();
    }
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    identifier_expression_located(files, file, node, name, depth + 1)
        .map(|(owner, expression)| eval_node(files, owner, expression, env, depth + 1))
        .unwrap_or(StaticValue::Unknown)
}

fn eval_template(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let mut out = String::new();
    for child in children(node) {
        match child.kind() {
            "string_fragment" => out.push_str(file.text(child)),
            "template_substitution" => {
                let Some(expression) = first(child) else {
                    return StaticValue::Unknown;
                };
                let value = eval_node(files, file, expression, env, depth + 1);
                let Some(text) = value.js_string() else {
                    return StaticValue::Unknown;
                };
                out.push_str(&text);
            }
            "escape_sequence" => return StaticValue::Unknown,
            _ => {}
        }
    }
    StaticValue::String(out)
}

fn eval_node(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let node = unwrap_static(node);
    if let Some(value) = literal(file, node) {
        return static_value(value);
    }
    match node.kind() {
        "identifier" => eval_identifier(files, file, node, env, depth + 1),
        "member_expression" => eval_member(files, file, node, env, depth + 1),
        "call_expression" => eval_call(files, file, node, env, depth + 1),
        "template_string" => eval_template(files, file, node, env, depth + 1),
        "ternary_expression" => {
            let Some(condition) = field(node, "condition") else {
                return StaticValue::Unknown;
            };
            let Some(truthy) = eval_node(files, file, condition, env, depth + 1).truthy() else {
                return StaticValue::Unknown;
            };
            let branch = if truthy {
                field(node, "consequence")
            } else {
                field(node, "alternative")
            };
            branch
                .map(|branch| eval_node(files, file, branch, env, depth + 1))
                .unwrap_or(StaticValue::Unknown)
        }
        "binary_expression" if file.name(node, "operator") == Some("+") => {
            let (Some(left), Some(right)) = (field(node, "left"), field(node, "right")) else {
                return StaticValue::Unknown;
            };
            let left = eval_node(files, file, left, env, depth + 1);
            let right = eval_node(files, file, right, env, depth + 1);
            match (left, right) {
                (StaticValue::String(left), StaticValue::String(right)) => {
                    StaticValue::String(left + &right)
                }
                (StaticValue::Number(left), StaticValue::Number(right)) => {
                    StaticValue::Number(left + right)
                }
                (left, right) => match (left.js_string(), right.js_string()) {
                    (Some(left), Some(right)) => StaticValue::String(left + &right),
                    _ => StaticValue::Unknown,
                },
            }
        }
        _ => StaticValue::Unknown,
    }
}

pub(crate) fn static_string(files: &Files, file: &File, node: Ast<'_>) -> Option<String> {
    match eval_node(files, file, node, &StaticEnv::new(), 0) {
        StaticValue::String(value) => Some(value),
        _ => None,
    }
}

fn string_literal(file: &File, node: Ast<'_>) -> Option<String> {
    match literal(file, unwrap_static(node)) {
        Some(Value::String(value)) => Some(value),
        _ => None,
    }
}

struct RouteCandidate {
    route: String,
    component: String,
    location: m::Location,
    depth: usize,
    template: bool,
}

struct RouteScan<'a> {
    files: &'a Files,
    components: &'a BTreeSet<String>,
    candidates: Vec<RouteCandidate>,
    diagnostics: Vec<m::Diagnostic>,
    scanned_arrays: BTreeSet<(String, usize)>,
}

fn pair_value<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    object_value(file, object, key)
}

fn join_route(parent: &str, child: &str) -> String {
    let joined = if child.starts_with('/') {
        child.to_owned()
    } else if child.is_empty() {
        parent.to_owned()
    } else if parent.is_empty() || parent == "/" {
        format!("/{child}")
    } else {
        format!("{parent}/{child}")
    };
    normalize_route(&joined)
}

fn normalize_route(path: &str) -> String {
    let mut normalized = if path.is_empty() {
        "/".to_owned()
    } else if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    while normalized.contains("//") {
        normalized = normalized.replace("//", "/");
    }
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    normalized
}

fn wildcard_route(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('*'))
}

fn parameterized_route(path: &str) -> bool {
    path.split('/')
        .any(|part| part.len() > 1 && (part.starts_with(':') || part.starts_with('$')))
}

fn external_import(files: &Files, file: &File, local: &str) -> bool {
    let Some((module, _)) = file.bindings.get(local) else {
        return false;
    };
    module.contains("node_modules/") || !files.contains_key(module)
}

fn external_callee(files: &Files, file: &File, call: Ast<'_>) -> bool {
    let Some(function) = field(call, "function").map(unwrap_static) else {
        return false;
    };
    match function.kind() {
        "identifier" => external_import(files, file, file.text(function)),
        "member_expression" => field(function, "object")
            .map(unwrap_static)
            .is_some_and(|object| {
                object.kind() == "identifier" && external_import(files, file, file.text(object))
            }),
        _ => false,
    }
}

fn external_jsx_tag(files: &Files, file: &File, open: Ast<'_>) -> bool {
    let Some(name) = field(open, "name") else {
        return false;
    };
    match name.kind() {
        "identifier" => external_import(files, file, file.text(name)),
        "member_expression" => field(name, "object")
            .map(unwrap_static)
            .is_some_and(|object| {
                object.kind() == "identifier" && external_import(files, file, file.text(object))
            }),
        _ => false,
    }
}

fn arrays_in_expression<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
    out: &mut Vec<(&'a File, Ast<'a>)>,
) {
    if depth > MAX_STATIC_DEPTH {
        return;
    }
    let node = unwrap_static(node);
    if node.kind() == "array" {
        out.push((file, node));
        return;
    }
    if node.kind() == "identifier" {
        if let Some((owner, expression)) =
            identifier_expression_located(files, file, node, file.text(node), depth + 1)
        {
            arrays_in_expression(files, owner, expression, depth + 1, out);
        }
        return;
    }
    if node.kind() == "object" {
        for pair in children(node) {
            if pair.kind() != "pair" {
                continue;
            }
            if let Some(value) = field(pair, "value") {
                arrays_in_expression(files, file, value, depth + 1, out);
            }
        }
    }
}

fn expression_arrays<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
) -> Vec<(&'a File, Ast<'a>)> {
    let mut out = Vec::new();
    arrays_in_expression(files, file, node, 0, &mut out);
    out
}

fn array_node<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    let node = unwrap_static(node);
    if node.kind() == "array" {
        return Some((file, node));
    }
    if node.kind() == "identifier" {
        return identifier_expression_located(files, file, node, file.text(node), depth + 1)
            .and_then(|(owner, expression)| array_node(files, owner, expression, depth + 1));
    }
    None
}

impl<'a> RouteScan<'a> {
    fn component_id(&self, file: &File, name: &str) -> Option<String> {
        let (target, exported) = symbol(self.files, file, name)?;
        let id = format!("{}#{exported}", target.path);
        self.components.contains(&id).then_some(id)
    }

    fn lazy_component(
        &self,
        file: &'a File,
        lazy: Ast<'a>,
    ) -> Result<Option<String>, m::Diagnostic> {
        for node in descendants(lazy) {
            if node.kind() != "call_expression"
                || field(node, "function").is_none_or(|f| f.kind() != "import")
            {
                continue;
            }
            let Some(request) = field(node, "arguments")
                .and_then(first)
                .and_then(|argument| string_literal(file, argument))
            else {
                continue;
            };
            let Some(module) = file.dynamic_imports.get(&request) else {
                continue;
            };
            let Some(target) = self.files.get(module) else {
                continue;
            };
            let resolved = crate::module_exports::resolve_default_export(self.files, target)
                .map_err(|error| m::Diagnostic {
                    code: "unresolved-default-export".into(),
                    message: format!("{}: {}", target.path, error.reason),
                    location: error.location,
                })?;
            let (target, exported) = resolved;
            if target.renderable_component_declaration(exported).is_none() {
                return Ok(None);
            }
            let id = format!("{}#{exported}", target.path);
            return Ok(self.components.contains(&id).then_some(id));
        }
        Ok(None)
    }

    fn expression_component(
        &mut self,
        file: &'a File,
        expression: Ast<'a>,
        depth: usize,
    ) -> Option<String> {
        if depth > MAX_STATIC_DEPTH {
            return None;
        }
        let expression = unwrap_static(expression);
        if expression.kind() == "identifier" {
            let name = file.text(expression);
            if let Some(component) = self.component_id(file, name) {
                return Some(component);
            }
            let (owner, resolved) =
                identifier_expression_located(self.files, file, expression, name, depth + 1)?;
            if owner.path == file.path && resolved.id() == expression.id() {
                return None;
            }
            if let Some(component) = self.expression_component(owner, resolved, depth + 1) {
                return Some(component);
            }
            return self.lazy_component_checked(owner, resolved);
        }
        if matches!(
            expression.kind(),
            "jsx_element" | "jsx_self_closing_element"
        ) {
            return self.jsx_component(file, expression);
        }
        self.lazy_component_checked(file, expression)
    }

    fn lazy_component_checked(&mut self, file: &'a File, lazy: Ast<'a>) -> Option<String> {
        match self.lazy_component(file, lazy) {
            Ok(component) => component,
            Err(diagnostic) => {
                self.diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn jsx_component(&self, file: &'a File, jsx: Ast<'a>) -> Option<String> {
        let jsx = unwrap_static(jsx);
        if !matches!(jsx.kind(), "jsx_element" | "jsx_self_closing_element") {
            return None;
        }
        descendants(jsx).into_iter().find_map(|node| {
            if !matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
                return None;
            }
            let open = field(node, "open_tag").unwrap_or(node);
            let name = file.name(open, "name")?;
            self.component_id(file, name)
        })
    }

    fn object_component(&mut self, file: &'a File, object: Ast<'a>) -> Option<String> {
        if let Some(lazy) = pair_value(file, object, "lazy")
            && let Some(component) = self.lazy_component_checked(file, lazy)
        {
            return Some(component);
        }
        if let Some(element) = pair_value(file, object, "element")
            && let Some(component) = self.jsx_component(file, element)
        {
            return Some(component);
        }
        for key in ["Component", "component"] {
            if let Some(component) = pair_value(file, object, key)
                && let Some(component) = self.expression_component(file, component, 0)
            {
                return Some(component);
            }
        }
        None
    }

    fn scan_arrays(&mut self, arrays: Vec<(&'a File, Ast<'a>)>) {
        for (owner, array) in arrays {
            if self
                .scanned_arrays
                .insert((owner.path.clone(), array.start_byte()))
            {
                self.visit_array(owner, array, "", 0);
            }
        }
    }

    fn scan_call(&mut self, file: &'a File, call: Ast<'a>) {
        if !external_callee(self.files, file, call) {
            return;
        }
        let arrays = field(call, "arguments")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .flat_map(|argument| expression_arrays(self.files, file, argument))
            .collect();
        self.scan_arrays(arrays);
    }

    fn scan_jsx(&mut self, file: &'a File, jsx: Ast<'a>) {
        let open = open_tag(jsx);
        if !external_jsx_tag(self.files, file, open) {
            return;
        }
        let arrays = children(open)
            .into_iter()
            .filter(|node| node.kind() == "jsx_attribute")
            .filter_map(|attribute| children(attribute).get(1).copied())
            .flat_map(|value| expression_arrays(self.files, file, value))
            .collect();
        self.scan_arrays(arrays);
    }

    fn visit_array(&mut self, file: &'a File, array: Ast<'a>, parent: &str, depth: usize) {
        for child in children(array) {
            if child.kind() == "object" {
                self.visit_object(file, child, parent, depth);
            }
        }
    }

    fn visit_object(&mut self, file: &'a File, object: Ast<'a>, parent: &str, depth: usize) {
        let path_node = pair_value(file, object, "path");
        let path = path_node.and_then(|node| static_string(self.files, file, node));
        let location = path_node
            .map(|node| file.loc(node))
            .unwrap_or_else(|| file.loc(object));
        if path_node.is_some() && path.is_none() {
            self.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: "Route path must be a statically resolvable string".into(),
                location: Some(location.clone()),
            });
        }
        let index = pair_value(file, object, "index")
            .is_some_and(|node| unwrap_static(node).kind() == "true");
        let mut base = parent.to_owned();
        let mut declares_screen = false;
        if let Some(path) = path {
            if wildcard_route(&path) {
                self.diagnostics.push(m::Diagnostic {
                    code: "unsupported-route".into(),
                    message: "Wildcard routes are not named screens".into(),
                    location: Some(location),
                });
                return;
            }
            base = join_route(parent, &path);
            declares_screen = true;
        } else if index {
            base = normalize_route(parent);
            declares_screen = true;
        }
        if declares_screen && let Some(component) = self.object_component(file, object) {
            self.candidates.push(RouteCandidate {
                template: parameterized_route(&base),
                route: base.clone(),
                component,
                location,
                depth,
            });
        }
        if let Some(children_node) = pair_value(file, object, "children")
            && let Some((owner, children_array)) = array_node(self.files, file, children_node, 0)
        {
            self.visit_array(owner, children_array, &base, depth + 1);
        }
    }
}

fn renders_no_ui(model: &m::SourceModel, component: &str) -> bool {
    let Some(component) = model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
    else {
        return false;
    };
    match &component.root {
        m::Node::Text(text) => text
            .parts
            .iter()
            .all(|part| matches!(part, m::Expr::Literal { value } if value.is_null())),
        m::Node::Fragment(fragment) => fragment.children.is_empty(),
        _ => false,
    }
}

fn discover_object_routes(files: &Files, model: &mut m::SourceModel) {
    let components: BTreeSet<String> = model
        .components
        .iter()
        .map(|component| component.id.clone())
        .collect();
    let mut scan = RouteScan {
        files,
        components: &components,
        candidates: Vec::new(),
        diagnostics: Vec::new(),
        scanned_arrays: BTreeSet::new(),
    };
    for file in files.values().filter(|file| !file.path.ends_with(".css")) {
        for node in descendants(file.tree.root_node()) {
            match node.kind() {
                "call_expression" => scan.scan_call(file, node),
                "jsx_element" | "jsx_self_closing_element" => scan.scan_jsx(file, node),
                _ => {}
            }
        }
    }
    let mut by_route: BTreeMap<String, Vec<RouteCandidate>> = BTreeMap::new();
    for candidate in scan.candidates {
        by_route
            .entry(candidate.route.clone())
            .or_default()
            .push(candidate);
    }
    for (route, candidates) in by_route {
        let mut chosen_index = 0;
        for (index, candidate) in candidates.iter().enumerate() {
            if candidate.depth > candidates[chosen_index].depth {
                chosen_index = index;
            }
        }
        let chosen = &candidates[chosen_index];
        for (index, duplicate) in candidates.iter().enumerate() {
            if index != chosen_index {
                scan.diagnostics.push(m::Diagnostic {
                    code: "duplicate-route".into(),
                    message: format!(
                        "{route}: using the deepest declaration; parent layout composition is not represented"
                    ),
                    location: Some(duplicate.location.clone()),
                });
            }
        }
        if renders_no_ui(model, &chosen.component) {
            scan.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: format!(
                    "{route}: route component renders no UI; redirect-only or behavior-only routes are not screens"
                ),
                location: Some(chosen.location.clone()),
            });
            continue;
        }
        let id = if chosen.template {
            format!("route-template:{route}")
        } else {
            format!("route:{route}")
        };
        if model.screens.iter().any(|screen| screen.id == id) {
            continue;
        }
        let name = chosen
            .component
            .rsplit_once('#')
            .map(|(_, name)| name)
            .unwrap_or(chosen.component.as_str());
        model.screens.push(m::Screen {
            route_template: chosen.template.then(|| route.clone()),
            id,
            name: name.into(),
            route: (!chosen.template).then(|| route.clone()),
            component: chosen.component.clone(),
            layout_chain: Vec::new(),
            origin: m::Origin::Syntax,
            location: chosen.location.clone(),
        });
    }
    model.diagnostics.extend(scan.diagnostics);
}

fn open_tag(node: Ast<'_>) -> Ast<'_> {
    field(node, "open_tag").unwrap_or(node)
}

fn jsx_attr<'a>(file: &File, open: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(open)
        .into_iter()
        .filter(|node| node.kind() == "jsx_attribute")
        .find(|node| first(*node).is_some_and(|name| file.text(name) == key))
        .and_then(|node| children(node).get(1).copied())
}

fn jsx_at<'a>(file: &'a File, location: &m::Location) -> Option<Ast<'a>> {
    descendants(file.tree.root_node()).into_iter().find(|node| {
        matches!(node.kind(), "jsx_element" | "jsx_self_closing_element")
            && node.start_byte() == location.start as usize
            && node.end_byte() == location.end as usize
    })
}

pub(crate) fn internal_route(route: &str) -> bool {
    route.starts_with('/') && !route.starts_with("//")
}

fn link_key(file: &File, open: Ast<'_>) -> Option<&'static str> {
    let name = file.name(open, "name")?;
    if name == "a" {
        return Some("href");
    }
    let (module, exported) = file.bindings.get(name)?;
    if module == "next/link" && exported == "default" {
        return Some("href");
    }
    (matches!(
        module.as_str(),
        "react-router" | "react-router-dom" | "react-router/dom"
    ) && matches!(exported.as_str(), "Link" | "NavLink"))
    .then_some("to")
}

fn resolve_link_targets(files: &Files, model: &mut m::SourceModel) {
    for edge in &mut model.edges {
        if edge.kind != m::EdgeKind::Link || !matches!(edge.to, m::EdgeTarget::Opaque { .. }) {
            continue;
        }
        let Some(file) = files.get(&edge.location.file) else {
            continue;
        };
        let Some(jsx) = jsx_at(file, &edge.location) else {
            continue;
        };
        let open = open_tag(jsx);
        let Some(key) = link_key(file, open) else {
            continue;
        };
        let Some(target) = jsx_attr(file, open, key) else {
            continue;
        };
        if let Some(route) = static_string(files, file, target)
            && internal_route(&route)
        {
            edge.to = m::EdgeTarget::Route { route };
        }
    }
}

fn react_router_export(file: &File, local: &str, exported_name: &str) -> bool {
    let Some((module, exported)) = file.bindings.get(local) else {
        return false;
    };
    matches!(
        module.as_str(),
        "react-router" | "react-router-dom" | "react-router/dom"
    ) && exported == exported_name
}

fn declaration_list(body: Ast<'_>) -> Vec<Ast<'_>> {
    children(body)
        .into_iter()
        .filter(|statement| {
            matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            )
        })
        .flat_map(children)
        .collect()
}

fn navigate_names(file: &File, function: Ast<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let Some(body) = field(function, "body") else {
        return names;
    };
    if body.kind() != "statement_block" {
        return names;
    }
    for variable in declaration_list(body) {
        if variable.kind() != "variable_declarator" {
            continue;
        }
        let Some(name) = file.name(variable, "name") else {
            continue;
        };
        let Some(call) = field(variable, "value")
            .map(unwrap_expr)
            .filter(|value| value.kind() == "call_expression")
        else {
            continue;
        };
        let Some(callee) = field(call, "function").map(unwrap_expr) else {
            continue;
        };
        if callee.kind() == "identifier"
            && react_router_export(file, file.text(callee), "useNavigate")
        {
            names.insert(name.to_owned());
        }
    }
    names
}

fn handler_function<'a>(file: &'a File, component: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let body = field(component, "body")?;
    if body.kind() != "statement_block" {
        return None;
    }
    for variable in declaration_list(body) {
        if variable.kind() == "variable_declarator"
            && file.name(variable, "name") == Some(name)
            && let Some(value) = field(variable, "value").map(unwrap_expr)
            && matches!(value.kind(), "arrow_function" | "function_expression")
        {
            return Some(value);
        }
    }
    children(body).into_iter().find(|statement| {
        statement.kind() == "function_declaration" && file.name(*statement, "name") == Some(name)
    })
}

fn navigate_calls<'a>(file: &File, root: Ast<'a>, names: &BTreeSet<String>) -> Vec<Ast<'a>> {
    descendants(root)
        .into_iter()
        .filter(|node| {
            node.kind() == "call_expression"
                && field(*node, "function")
                    .map(unwrap_expr)
                    .is_some_and(|function| {
                        function.kind() == "identifier" && names.contains(file.text(function))
                    })
        })
        .collect()
}

fn edge_text(file: &File, expression: Option<Ast<'_>>) -> m::Expr {
    expression
        .and_then(|expression| literal(file, unwrap_expr(expression)))
        .map(|value| m::Expr::Literal { value })
        .unwrap_or_else(|| m::Expr::Opaque {
            text: expression
                .map(|expression| file.text(expression).into())
                .unwrap_or_default(),
            reads: vec![],
        })
}

fn discover_navigate_edges(files: &Files, model: &mut m::SourceModel) {
    let mut additions = Vec::new();
    for component in &model.components {
        let Some((path, name)) = component.id.rsplit_once('#') else {
            continue;
        };
        let Some(file) = files.get(path) else {
            continue;
        };
        if !file.src.contains("useNavigate") {
            continue;
        }
        let Some((_, function)) = file.functions().into_iter().find(|(n, _)| *n == name) else {
            continue;
        };
        let navigate = navigate_names(file, function);
        if navigate.is_empty() {
            continue;
        }
        let mut nodes = vec![&component.root];
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children());
            if !matches!(
                node,
                m::Node::Element(_) | m::Node::Instance(_) | m::Node::Placeholder(_)
            ) {
                continue;
            }
            let location = node.location();
            if location.file != file.path {
                continue;
            }
            let Some(jsx) = jsx_at(file, location) else {
                continue;
            };
            let open = open_tag(jsx);
            let Some(trigger) = jsx_attr(file, open, "onClick").map(unwrap_expr) else {
                continue;
            };
            let handler = match trigger.kind() {
                "identifier" => handler_function(file, function, file.text(trigger)),
                "arrow_function" | "function_expression" => Some(trigger),
                _ => None,
            };
            let Some(handler) = handler else {
                continue;
            };
            for (index, call) in navigate_calls(file, handler, &navigate)
                .into_iter()
                .enumerate()
            {
                let argument = field(call, "arguments").and_then(first);
                let to = argument
                    .and_then(|argument| static_string(files, file, argument))
                    .filter(|route| internal_route(route))
                    .map(|route| m::EdgeTarget::Route { route })
                    .unwrap_or_else(|| m::EdgeTarget::Opaque {
                        expr: edge_text(file, argument),
                    });
                additions.push(m::Edge {
                    id: if index == 0 {
                        format!("{}:navigate", node.id())
                    } else {
                        format!("{}:navigate.{}", node.id(), index + 1)
                    },
                    from: node.id().into(),
                    kind: m::EdgeKind::Navigate,
                    to,
                    origin: m::Origin::Syntax,
                    location: file.loc(call),
                });
            }
        }
    }
    let existing: BTreeSet<String> = model.edges.iter().map(|edge| edge.id.clone()).collect();
    additions.retain(|edge| !existing.contains(&edge.id));
    model.edges.extend(additions);
}

struct TanstackRoute {
    local: String,
    module: String,
    path: String,
    parent: String,
    location: m::Location,
}

fn tanstack_updates(files: &Files) -> Vec<TanstackRoute> {
    let mut routes = Vec::new();
    for file in files.values().filter(|file| !file.path.ends_with(".css")) {
        for declaration in file.declarations() {
            if declaration.kind() != "variable_declarator" {
                continue;
            }
            let Some(local) = file
                .name(declaration, "name")
                .filter(|name| {
                    !name.is_empty()
                        && name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                })
                .map(str::to_owned)
            else {
                continue;
            };
            let Some(call) = field(declaration, "value").map(unwrap_static) else {
                continue;
            };
            if call.kind() != "call_expression" {
                continue;
            }
            let Some(function) = field(call, "function").map(unwrap_static) else {
                continue;
            };
            if function.kind() != "member_expression"
                || file.name(function, "property") != Some("update")
            {
                continue;
            }
            let Some(receiver) = field(function, "object").map(unwrap_static) else {
                continue;
            };
            if receiver.kind() != "identifier" {
                continue;
            }
            let Some((module, exported)) = file.bindings.get(file.text(receiver)) else {
                continue;
            };
            if exported != "Route" {
                continue;
            }
            let Some(options) = field(call, "arguments")
                .and_then(first)
                .map(unwrap_static)
                .filter(|node| node.kind() == "object")
            else {
                continue;
            };
            let Some(parent_node) = object_value(file, options, "getParentRoute") else {
                continue;
            };
            // Pathless TanStack layout routes omit `path` but still participate in the
            // generated parent chain. Keep them as zero-width segments rather than dropping
            // the whole subtree; route nodes themselves are filtered out below.
            let path = object_value(file, options, "path")
                .and_then(|node| static_string(files, file, node))
                .unwrap_or_default();
            let parent = descendants(parent_node)
                .into_iter()
                .find(|node| node.kind() == "identifier" && file.text(*node) != "getParentRoute")
                .map(|node| file.text(node).to_owned())
                .unwrap_or_default();
            routes.push(TanstackRoute {
                local,
                module: module.clone(),
                path,
                parent,
                location: file.loc(options),
            });
        }
    }
    routes
}

fn pair_key(file: &File, pair: Ast<'_>) -> Option<String> {
    if pair.kind() != "pair" {
        return None;
    }
    let key_node = field(pair, "key")?;
    let text = file.text(key_node);
    Some(
        text.strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(text)
            .to_owned(),
    )
}

/// Read a finite object map whose values are statically resolvable components. Dynamic
/// routes often select their error/status body through such a closed map keyed by the one
/// route parameter. Only maps with multiple component-valued entries are evidence; ordinary
/// one-entry config objects are not treated as route values.
fn finite_component_map_keys(
    files: &Files,
    scan: &RouteScan<'_>,
    path: &str,
    parameter: &str,
) -> Vec<String> {
    let Some(file) = files.get(path) else {
        return Vec::new();
    };
    let Some(component) = tanstack_component(files, scan, path) else {
        return Vec::new();
    };
    let Some((_, view)) = file
        .functions()
        .into_iter()
        .find(|(name, _)| format!("{path}#{name}") == component)
    else {
        return Vec::new();
    };
    let Some(body) = field(view, "body") else {
        return Vec::new();
    };
    let declarations: Vec<_> = children(body)
        .into_iter()
        .filter(|statement| {
            statement.kind() == "lexical_declaration" && file.text(*statement).starts_with("const ")
        })
        .flat_map(children)
        .filter(|n| n.kind() == "variable_declarator")
        .collect();
    let from_route = declarations.iter().any(|n| {
        field(*n, "name")
            .filter(|p| p.kind() == "object_pattern")
            .is_some_and(|p| {
                children(p).into_iter().any(|k| {
                    k.kind() == "shorthand_property_identifier_pattern" && file.text(k) == parameter
                })
            })
            && field(*n, "value")
                .filter(|v| v.kind() == "call_expression")
                .and_then(|call| field(call, "function"))
                .is_some_and(|callee| {
                    callee.kind() == "member_expression"
                        && file.name(callee, "object") == Some("Route")
                        && file.name(callee, "property") == Some("useParams")
                })
    });
    if !from_route {
        return Vec::new();
    }
    let returned_tags: BTreeSet<_> = children(body)
        .into_iter()
        .filter(|n| n.kind() == "return_statement")
        .flat_map(descendants)
        .filter(|n| matches!(n.kind(), "jsx_self_closing_element" | "jsx_opening_element"))
        .filter_map(|n| file.name(n, "name"))
        .collect();
    for decl in &declarations {
        if !file
            .name(*decl, "name")
            .is_some_and(|n| returned_tags.contains(n))
        {
            continue;
        }
        let Some(mut value) = field(*decl, "value").map(unwrap_static) else {
            continue;
        };
        if value.kind() == "binary_expression"
            && matches!(file.name(value, "operator"), Some("||" | "??"))
        {
            let Some(left) = field(value, "left").map(unwrap_static) else {
                continue;
            };
            value = left;
        }
        if value.kind() != "subscript_expression" || file.name(value, "index") != Some(parameter) {
            continue;
        }
        let Some(map_name) = file.name(value, "object") else {
            continue;
        };
        let Some(map) = declarations
            .iter()
            .find(|n| file.name(**n, "name") == Some(map_name))
            .and_then(|n| field(*n, "value"))
            .map(unwrap_static)
            .filter(|n| n.kind() == "object")
        else {
            continue;
        };
        let keys: Option<Vec<_>> = children(map)
            .into_iter()
            .filter(|n| n.kind() != "comment")
            .map(|pair| {
                let key = pair_key(file, pair)?;
                if key.is_empty() || key.contains(['/', '$', '*', '?', '#']) {
                    return None;
                }
                let value = field(pair, "value").map(unwrap_static)?;
                if value.kind() != "identifier" {
                    return None;
                }
                scan.component_id(file, file.text(value))?;
                Some(key)
            })
            .collect();
        if let Some(keys) = keys
            && keys.len() >= 2
        {
            return keys;
        }
    }
    Vec::new()
}

fn concrete_dynamic_paths(
    files: &Files,
    scan: &RouteScan<'_>,
    route: &TanstackRoute,
    full: &str,
) -> Vec<String> {
    let segments: Vec<&str> = full.split('/').filter(|part| !part.is_empty()).collect();
    let dynamic: Vec<usize> = segments
        .iter()
        .enumerate()
        .filter_map(|(index, part)| part.starts_with('$').then_some(index))
        .collect();
    if dynamic.len() != 1 || full.contains('*') {
        return Vec::new();
    }
    finite_component_map_keys(files, scan, &route.module, &segments[dynamic[0]][1..])
        .into_iter()
        .map(|key| {
            let mut parts = segments.clone();
            parts[dynamic[0]] = key.as_str();
            format!("/{}", parts.join("/"))
        })
        .collect()
}

fn generated_layout_route(
    route: &TanstackRoute,
    by_local: &BTreeMap<String, TanstackRoute>,
) -> bool {
    let layout_module = route
        .module
        .rsplit('/')
        .next()
        .is_some_and(|name| matches!(name, "route.ts" | "route.tsx"));
    by_local
        .values()
        .any(|child| child.parent == route.local && (layout_module || child.path == "/"))
}

fn tanstack_component(files: &Files, scan: &RouteScan<'_>, path: &str) -> Option<String> {
    let file = files.get(path)?;
    for node in descendants(file.tree.root_node()) {
        if node.kind() != "object" {
            continue;
        }
        let Some(component) = object_value(file, node, "component").map(unwrap_static) else {
            continue;
        };
        if component.kind() == "identifier"
            && let Some(id) = scan.component_id(file, file.text(component))
        {
            return Some(id);
        }
        if matches!(component.kind(), "arrow_function" | "function_expression") {
            let id = format!("{}#Route", file.path);
            if scan.components.contains(&id) {
                return Some(id);
            }
        }
    }
    None
}

fn tanstack_full_path(
    local: &str,
    by_local: &BTreeMap<String, TanstackRoute>,
    memo: &mut BTreeMap<String, Option<String>>,
    active: &mut BTreeSet<String>,
) -> Option<String> {
    if let Some(path) = memo.get(local) {
        return path.clone();
    }
    if !active.insert(local.to_owned()) {
        return None;
    }
    let route = by_local.get(local)?;
    let parent = if route.parent.to_ascii_lowercase().contains("rootroute") {
        Some(String::new())
    } else if by_local.contains_key(&route.parent) {
        tanstack_full_path(&route.parent, by_local, memo, active)
    } else {
        None
    }?;
    let child = route.path.trim_matches('/');
    let full = if child.is_empty() {
        if parent.is_empty() {
            "/".into()
        } else {
            parent
        }
    } else if parent.is_empty() {
        normalize_route(&route.path)
    } else {
        normalize_route(&format!("{}/{child}", parent.trim_end_matches('/')))
    };
    active.remove(local);
    memo.insert(local.to_owned(), Some(full.clone()));
    Some(full)
}

fn discover_tanstack_routes(files: &Files, model: &mut m::SourceModel) {
    let updates = tanstack_updates(files);
    if updates.is_empty() {
        return;
    }
    let components: BTreeSet<String> = model
        .components
        .iter()
        .map(|component| component.id.clone())
        .collect();
    let scan = RouteScan {
        files,
        components: &components,
        candidates: Vec::new(),
        diagnostics: Vec::new(),
        scanned_arrays: BTreeSet::new(),
    };
    let by_local: BTreeMap<_, _> = updates
        .into_iter()
        .map(|route| (route.local.clone(), route))
        .collect();
    let mut memo = BTreeMap::new();
    for local in by_local.keys().cloned().collect::<Vec<_>>() {
        let mut active = BTreeSet::new();
        tanstack_full_path(&local, &by_local, &mut memo, &mut active);
    }
    for (local, route) in &by_local {
        let Some(full) = memo.get(local).cloned().flatten() else {
            continue;
        };
        // Zero-width pathless layout segments exist only to join their children in the
        // generated parent chain. They are not independently addressable screens.
        if route.path.is_empty() || full.contains('*') || generated_layout_route(route, &by_local) {
            continue;
        }
        let parameterized = full.contains('$');
        let paths = if parameterized {
            if full
                .split('/')
                .filter(|part| part.contains('$'))
                .any(|part| {
                    part.strip_prefix('$').is_none_or(|name| {
                        name.is_empty()
                            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    })
                })
            {
                continue;
            }
            concrete_dynamic_paths(files, &scan, route, &full)
        } else {
            vec![full.clone()]
        };
        let Some(component) = tanstack_component(files, &scan, &route.module) else {
            continue;
        };
        if parameterized && paths.is_empty() {
            let id = format!("route-template:{full}");
            if !model.screens.iter().any(|screen| screen.id == id) {
                model.screens.push(m::Screen {
                    id,
                    name: full.clone(),
                    route_template: Some(full),
                    route: None,
                    component,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location: route.location.clone(),
                });
            }
            continue;
        }
        for full in paths {
            if model
                .screens
                .iter()
                .any(|screen| screen.route.as_deref() == Some(full.as_str()))
            {
                continue;
            }
            let name = component
                .rsplit_once('#')
                .map(|(_, name)| name)
                .unwrap_or(component.as_str());
            model.screens.push(m::Screen {
                route_template: None,
                id: format!("route:{full}"),
                name: name.into(),
                route: Some(full),
                component: component.clone(),
                layout_chain: Vec::new(),
                origin: m::Origin::Syntax,
                location: route.location.clone(),
            });
        }
    }
}

fn collect_next_redirect_calls<'a>(file: &'a File, node: Ast<'a>, out: &mut Vec<Ast<'a>>) {
    if matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    ) {
        return;
    }
    if crate::module_exports::next_navigation_redirect_name(file, node).is_some() {
        out.push(node);
    }
    for child in children(node) {
        collect_next_redirect_calls(file, child, out);
    }
}

fn discover_next_redirect_edges(files: &Files, model: &mut m::SourceModel) {
    let mut additions = Vec::new();
    for component in &model.components {
        let Some((path, name)) = component.id.rsplit_once('#') else {
            continue;
        };
        let Some(file) = files.get(path) else {
            continue;
        };
        if !file
            .bindings
            .values()
            .any(|(module, _)| module == "next/navigation")
        {
            continue;
        }
        let Some(function) = file.component_declaration(name) else {
            continue;
        };
        let Some(body) = field(function, "body") else {
            continue;
        };
        let mut calls = Vec::new();
        collect_next_redirect_calls(file, body, &mut calls);
        for (index, call) in calls.into_iter().enumerate() {
            let argument = field(call, "arguments").and_then(first);
            let to = argument
                .and_then(|argument| static_string(files, file, argument))
                .filter(|route| internal_route(route))
                .map(|route| m::EdgeTarget::Route { route })
                .unwrap_or_else(|| m::EdgeTarget::Opaque {
                    expr: edge_text(file, argument),
                });
            let root_id = component.root.id();
            additions.push(m::Edge {
                id: if index == 0 {
                    format!("{root_id}:redirect")
                } else {
                    format!("{root_id}:redirect.{}", index + 1)
                },
                from: root_id.into(),
                kind: m::EdgeKind::Navigate,
                to,
                origin: m::Origin::Syntax,
                location: file.loc(call),
            });
        }
    }
    let existing: BTreeSet<String> = model.edges.iter().map(|edge| edge.id.clone()).collect();
    additions.retain(|edge| !existing.contains(&edge.id));
    model.edges.extend(additions);
}

/// Adds React Router object-route screens and imperative navigation edges, then improves
/// declarative link targets that use the same constant-expression subset.
pub(crate) fn discover(files: &Files, model: &mut m::SourceModel) {
    discover_object_routes(files, model);
    discover_tanstack_routes(files, model);
    resolve_link_targets(files, model);
    discover_navigate_edges(files, model);
    discover_next_redirect_edges(files, model);
}

#[cfg(test)]
mod tests {
    use dui_core::source_model as m;
    use std::{fs, path::Path};

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        fs::write(file, text).expect("write");
    }

    #[test]
    fn object_routes_and_navigation_edges_use_statically_declared_syntax() {
        let project = tempfile::tempdir().expect("tempdir");
        let root = project.path();
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#,
        );
        write(
            root,
            "src/main.tsx",
            r#"import { createRouter } from "./router";
createRouter();
"#,
        );
        write(
            root,
            "src/config/paths.ts",
            r#"export const paths = {
  home: { path: "/", getHref: () => "/" },
  login: {
    path: "/login",
    getHref: (next?: string) => `/login${next ? `?next=${next}` : ""}`,
  },
  app: {
    root: { path: "/app", getHref: () => "/app" },
    dashboard: { path: "", getHref: () => "/app" },
    users: { path: "users", getHref: () => "/app/users" },
  },
} as const;
"#,
        );
        write(
            root,
            "src/router.tsx",
            r#"import { createBrowserRouter } from "react-router";
import { paths } from "@/config/paths";
import Shell from "./shell";

export const createRouter = () => createBrowserRouter([
  { path: paths.home.path, lazy: () => import("./routes/home").then((m) => m) },
  { path: paths.login.path, lazy: () => import("./routes/login").then((m) => m) },
  {
    path: paths.app.root.path,
    element: <Shell />,
    children: [
      { path: paths.app.dashboard.path, lazy: () => import("./routes/dashboard").then((m) => m) },
      { path: paths.app.users.path, lazy: () => import("./routes/users").then((m) => m) },
      { path: "*", lazy: () => import("./routes/missing").then((m) => m) },
    ],
  },
]);
"#,
        );
        write(
            root,
            "src/shell.tsx",
            "export default function Shell() { return <main />; }\n",
        );
        write(
            root,
            "src/button.tsx",
            r#"import * as React from "react";
const Button = React.forwardRef(function Button(props, ref) {
  return <button ref={ref} {...props} />;
});
export { Button };
"#,
        );
        write(
            root,
            "src/routes/home.tsx",
            r#"import { NavLink, useNavigate } from "react-router";
import { paths } from "@/config/paths";
import { Button } from "../button";

const HomeRoute = () => {
  const go = useNavigate();
  const start = () => {
    if (ready) {
      go(paths.app.dashboard.getHref());
    } else {
      go(paths.login.getHref());
    }
  };
  return <>
    <Button onClick={start}>Start</Button>
    <NavLink to={paths.login.getHref()}>Sign in</NavLink>
  </>;
};
export default HomeRoute;
"#,
        );
        for (file, name) in [
            ("login", "LoginRoute"),
            ("dashboard", "DashboardRoute"),
            ("users", "UsersRoute"),
            ("missing", "MissingRoute"),
        ] {
            write(
                root,
                &format!("src/routes/{file}.tsx"),
                &format!("export default function {name}() {{ return <main />; }}\n"),
            );
        }

        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        let routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        assert_eq!(routes, ["/", "/app", "/app/users", "/login"]);
        let app = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/app"))
            .expect("app screen");
        assert!(app.component.ends_with("dashboard.tsx#DashboardRoute"));
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "duplicate-route")
        );
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unsupported-route")
        );

        let navigate: Vec<_> = model
            .edges
            .iter()
            .filter(|edge| edge.kind == m::EdgeKind::Navigate)
            .collect();
        assert_eq!(navigate.len(), 2);
        let destinations: Vec<_> = navigate
            .iter()
            .map(|edge| match &edge.to {
                m::EdgeTarget::Screen { screen } => screen.as_str(),
                _ => "unresolved",
            })
            .collect();
        assert_eq!(destinations, ["route:/app", "route:/login"]);
        assert!(
            model.edges.iter().any(|edge| {
                edge.kind == m::EdgeKind::Link
                    && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/login")
            }),
            "NavLink target resolves to the login screen"
        );
        let relations = model.screen_edges();
        for edge in &navigate {
            assert!(
                relations
                    .iter()
                    .any(|relation| relation.from == "route:/" && relation.edge == edge.id),
                "landing relation for {}",
                edge.id
            );
        }
    }

    #[test]
    fn tanstack_generated_pathless_inline_and_finite_dynamic_routes() {
        let project = tempfile::tempdir().expect("tempdir");
        let root = project.path();
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#,
        );
        write(
            root,
            "src/main.tsx",
            "import { routeTree } from './routeTree.gen';\nconsole.log(routeTree);\n",
        );
        write(
            root,
            "src/routeTree.gen.ts",
            r#"import { Route as rootRouteImport } from './routes/__root'
import { Route as ClerkRouteRouteImport } from './routes/clerk/route'
import { Route as AuthenticatedRouteRouteImport } from './routes/_authenticated/route'
import { Route as ClerkauthRouteRouteImport } from './routes/clerk/(auth)/route'
import { Route as AuthenticatedSettingsRouteRouteImport } from './routes/_authenticated/settings/route'
import { Route as ClerkauthSignInRouteImport } from './routes/clerk/(auth)/sign-in'
import { Route as AuthenticatedErrorsErrorRouteImport } from './routes/_authenticated/errors/$error'
import { Route as AuthenticatedSettingsIndexRouteImport } from './routes/_authenticated/settings/index'

const ClerkRouteRoute = ClerkRouteRouteImport.update({
  id: '/clerk',
  path: '/clerk',
  getParentRoute: () => rootRouteImport,
} as any)
const AuthenticatedRouteRoute = AuthenticatedRouteRouteImport.update({
  id: '/_authenticated',
  getParentRoute: () => rootRouteImport,
} as any)
const ClerkauthRouteRoute = ClerkauthRouteRouteImport.update({
  id: '/(auth)',
  getParentRoute: () => ClerkRouteRoute,
} as any)
const AuthenticatedSettingsRouteRoute =
  AuthenticatedSettingsRouteRouteImport.update({
    id: '/settings',
    path: '/settings',
    getParentRoute: () => AuthenticatedRouteRoute,
  } as any)
const ClerkauthSignInRoute = ClerkauthSignInRouteImport.update({
  id: '/sign-in',
  path: '/sign-in',
  getParentRoute: () => ClerkauthRouteRoute,
} as any)
const AuthenticatedErrorsErrorRoute =
  AuthenticatedErrorsErrorRouteImport.update({
    id: '/errors/$error',
    path: '/errors/$error',
    getParentRoute: () => AuthenticatedRouteRoute,
  } as any)
const AuthenticatedSettingsIndexRoute =
  AuthenticatedSettingsIndexRouteImport.update({
    id: '/',
    path: '/',
    getParentRoute: () => AuthenticatedSettingsRouteRoute,
  } as any)

export const routeTree = rootRouteImport
"#,
        );
        write(
            root,
            "src/routes/__root.tsx",
            "export const Route = { component: () => <main /> };\n",
        );
        write(
            root,
            "src/routes/clerk/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/_authenticated/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/clerk/(auth)/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk/(auth)')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/clerk/(auth)/sign-in.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk/(auth)/sign-in')({
  component: () => <main>Sign in</main>,
})
"#,
        );
        write(
            root,
            "src/routes/_authenticated/settings/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated/settings')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/_authenticated/settings/index.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated/settings/')({
  component: () => <main>Settings</main>,
})
"#,
        );
        for (file, component) in [
            ("unauthorized-error", "UnauthorisedError"),
            ("forbidden", "ForbiddenError"),
            ("not-found-error", "NotFoundError"),
            ("general-error", "GeneralError"),
            ("maintenance-error", "MaintenanceError"),
        ] {
            write(
                root,
                &format!("src/features/errors/{file}.tsx"),
                &format!("export function {component}() {{ return <main /> }}\n"),
            );
        }
        write(
            root,
            "src/routes/_authenticated/errors/$error.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
import type { ComponentType } from 'react'
import { UnauthorisedError } from '@/features/errors/unauthorized-error'
import { ForbiddenError } from '@/features/errors/forbidden'
import { NotFoundError } from '@/features/errors/not-found-error'
import { GeneralError } from '@/features/errors/general-error'
import { MaintenanceError } from '@/features/errors/maintenance-error'

export const Route = createFileRoute('/_authenticated/errors/$error')({
  component: RouteComponent,
})

function RouteComponent() {
  const errorMap: Record<string, ComponentType> = {
    unauthorized: UnauthorisedError,
    forbidden: ForbiddenError,
    'not-found': NotFoundError,
    'internal-server-error': GeneralError,
    'maintenance-error': MaintenanceError,
  }
  const { error } = Route.useParams()
  const ErrorView = errorMap[error] || NotFoundError
  return <ErrorView />
}
"#,
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        let mut routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        routes.sort();
        assert_eq!(
            routes,
            [
                "/clerk/sign-in",
                "/errors/forbidden",
                "/errors/internal-server-error",
                "/errors/maintenance-error",
                "/errors/not-found",
                "/errors/unauthorized",
                "/settings",
            ]
        );
        let sign_in = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/clerk/sign-in"))
            .expect("sign-in screen");
        assert!(sign_in.component.ends_with("sign-in.tsx#Route"));
        let settings = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/settings"))
            .expect("settings screen");
        assert!(settings.component.contains("settings/index.tsx#"));
    }
}

#[cfg(test)]
mod template_tests {
    use std::{fs, path::Path};
    #[test]
    fn named_parameters_link_the_index_leaf_without_concrete_values() {
        let root = tempfile::tempdir().expect("fixture");
        let write =
            |path: &str, text: &str| fs::write(root.path().join(path), text).expect("write");
        write("main.tsx", "import './tree';");
        write(
            "tree.ts",
            r#"import {Route as rootRoute} from './root';
import {Route as HouseSource} from './house';
import {Route as IndexSource} from './index';
import {Route as WildSource} from './wild';
const HouseRoute=HouseSource.update({getParentRoute:()=>rootRoute,path:'/houses/$houseId'});
const IndexRoute=IndexSource.update({getParentRoute:()=>HouseRoute,path:'/'});
const WildRoute=WildSource.update({getParentRoute:()=>rootRoute,path:'/$'});"#,
        );
        for (path, name) in [
            ("root.tsx", "Root"),
            ("house.tsx", "Frame"),
            ("index.tsx", "Inventory"),
            ("wild.tsx", "Wildcard"),
        ] {
            write(
                path,
                &format!(
                    "export const Route={{component:{name}}}; export function {name}(){{return <main>{name}</main>;}}"
                ),
            );
        }
        let model = crate::extract(root.path(), Path::new("main.tsx")).expect("model");
        let templates: Vec<_> = model
            .screens
            .iter()
            .filter(|s| s.route_template.is_some())
            .collect();
        assert_eq!(templates.len(), 1);
        assert_eq!(
            templates[0].route_template.as_deref(),
            Some("/houses/$houseId")
        );
        assert_eq!(templates[0].component, "index.tsx#Inventory");
        assert!(templates[0].route.is_none());
    }
}

#[cfg(test)]
mod object_config_tests {
    use std::{fs, path::Path};

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        fs::write(file, text).expect("write");
    }

    fn routed(model: &dui_core::source_model::SourceModel) -> Vec<(Option<&str>, Option<&str>)> {
        let mut out: Vec<_> = model
            .screens
            .iter()
            .map(|screen| (screen.route.as_deref(), screen.route_template.as_deref()))
            .filter(|(route, template)| route.is_some() || template.is_some())
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn object_arrays_flowing_to_an_imported_factory_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { boot } from "./router";
boot();
"#,
        );
        write(
            root,
            "src/router.tsx",
            r#"import { createRouter } from "router-package";
import { lazy } from "view-runtime";
import Home from "./pages/home";
import Settings from "./pages/settings";
import GeneralSettings from "./pages/general-settings";
import Missing from "./pages/missing";
import Redirective from "./pages/redirective";
import NullRedirect from "./pages/null-redirect";
const lazyProject = (load: () => Promise<unknown>) => lazy(load);
const Details = lazyProject(() => import("./pages/details"));
export function boot() {
  return createRouter({
    routes: [
      { path: "/", component: Home },
      { path: "/items/:itemId", component: Details },
      { path: "/settings", component: Settings, children: [
        { path: "general", component: GeneralSettings },
      ] },
      { path: "/missing", component: Missing },
      { path: "/redirect", component: Redirective },
      { path: "/null-redirect", component: NullRedirect },
      { path: "/*rest", component: Missing },
    ],
  });
}
"#,
        );
        for (path, name) in [
            ("home", "Home"),
            ("settings", "Settings"),
            ("general-settings", "GeneralSettings"),
            ("missing", "Missing"),
            ("redirective", "Redirective"),
        ] {
            write(
                root,
                &format!("src/pages/{path}.tsx"),
                &format!("export default function {name}() {{ return <main />; }}\n"),
            );
        }
        write(
            root,
            "src/pages/null-redirect.tsx",
            "import { useNavigate, onSettled } from \"runtime-package\";\nexport default function NullRedirect() { const navigate = useNavigate(); onSettled(() => { navigate('/'); }); return null; }\n",
        );
        write(
            root,
            "src/pages/details.tsx",
            "import { Details } from \"./details-impl\";\nexport default Details;\n",
        );
        write(
            root,
            "src/pages/details-impl.tsx",
            "export function Details() { return <main />; }\n",
        );

        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(
            routed(&model),
            [
                (None, Some("/items/:itemId")),
                (Some("/"), None),
                (Some("/missing"), None),
                (Some("/redirect"), None),
                (Some("/settings"), None),
                (Some("/settings/general"), None),
            ]
        );
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unresolved-route"
                    && diagnostic.message.contains("/null-redirect"))
        );

        let details = model
            .screens
            .iter()
            .find(|screen| screen.route_template.as_deref() == Some("/items/:itemId"))
            .expect("details template");
        assert_eq!(details.component, "src/pages/details-impl.tsx#Details");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unsupported-route")
        );
    }

    #[test]
    fn object_arrays_flowing_to_an_imported_jsx_prop_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { Router } from "router-package";
import Home from "./home";
const routes = [{ path: "/", component: Home }];
export function App() { return <Router routes={routes} />; }
"#,
        );
        write(
            root,
            "src/home.tsx",
            "export default function Home() { return <main />; }
",
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(routed(&model), [(Some("/"), None)]);
    }

    #[test]
    fn arrays_without_router_flow_do_not_become_screens() {
        for (name, body) in [
            (
                "links",
                r#"export function App() {
  const items = [
    { path: "/", component: Home, icon: "home" },
    { path: "/settings", component: Settings, icon: "settings" },
  ];
  return <nav>{items.map((item) => <a href={item.path}>{item.icon}</a>)}</nav>;
}
function Home() { return <main />; }
function Settings() { return <main />; }
"#,
            ),
            (
                "local",
                r#"import Home from "./home";
const routes = [{ path: "/", component: Home }];
function useLocal(value: unknown) { return value; }
useLocal(routes);
export function App() { return <Home />; }
"#,
            ),
        ] {
            let project = tempfile::tempdir().expect(name);
            let root = project.path();
            write(root, "src/main.tsx", body);
            write(
                root,
                "src/home.tsx",
                "export default function Home() { return <main />; }\n",
            );
            let model = crate::extract(root, Path::new("src/main.tsx")).expect(name);
            assert_eq!(routed(&model), [], "{name}");
        }
    }

    #[test]
    fn non_literal_paths_do_not_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { createRouter } from "router-package";
import Home from "./home";
declare const runtimePath: string;
createRouter([{ path: runtimePath, component: Home }]);
export function App() { return <Home />; }
"#,
        );
        write(
            root,
            "src/home.tsx",
            "export default function Home() { return <main />; }\n",
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(routed(&model), []);
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unresolved-route")
        );
    }

    #[test]
    fn next_link_and_navigation_redirects_distinguish_static_and_dynamic_targets() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/app/layout.tsx",
            r#"import Link from "next/link";
import { redirect } from "next/navigation";
const DOCS_URL = "/docs";
declare const signedIn: boolean;
declare const dynamicTarget: string;
export default function RootLayout({ children }: { children: React.ReactNode }) {
  if (!signedIn) {
    redirect("/login");
  }
  return (
    <div>
      <Link href="/pricing">Pricing</Link>
      <Link href={DOCS_URL}>Docs</Link>
      <Link href={dynamicTarget}>Dynamic</Link>
      <Link href={`/orders/${dynamicTarget}`}>Template</Link>
      <a href="/about">About</a>
      {children}
    </div>
  );
}
"#,
        );
        write(
            root,
            "src/app/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Home() {
  redirect("/dashboard");
}
"#,
        );
        write(
            root,
            "src/app/legacy/page.ts",
            r#"import { permanentRedirect } from "next/navigation";
export default function Legacy() {
  permanentRedirect("/pricing");
}
"#,
        );
        write(
            root,
            "src/app/jump/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Jump({ searchParams }: { searchParams: { next: string } }) {
  redirect(searchParams.next);
}
"#,
        );
        let entries = vec![
            std::path::PathBuf::from("src/app/layout.tsx"),
            std::path::PathBuf::from("src/app/page.tsx"),
            std::path::PathBuf::from("src/app/legacy/page.ts"),
            std::path::PathBuf::from("src/app/jump/page.tsx"),
        ];
        let (model, defaults) =
            crate::extract_entries_with_oracle_and_defaults(root, &entries, None)
                .expect("extract next entries");

        let route_targets: Vec<&str> = model
            .edges
            .iter()
            .filter_map(|edge| match &edge.to {
                dui_core::source_model::EdgeTarget::Route { route } => Some(route.as_str()),
                dui_core::source_model::EdgeTarget::Screen { .. }
                | dui_core::source_model::EdgeTarget::Opaque { .. } => None,
            })
            .collect();
        assert!(route_targets.contains(&"/pricing"));
        assert!(route_targets.contains(&"/docs"));
        assert!(route_targets.contains(&"/about"));
        assert!(route_targets.contains(&"/login"));

        let opaque_links = model
            .edges
            .iter()
            .filter(|edge| {
                edge.kind == dui_core::source_model::EdgeKind::Link
                    && matches!(edge.to, dui_core::source_model::EdgeTarget::Opaque { .. })
            })
            .count();
        assert_eq!(opaque_links, 2);

        assert!(matches!(
            defaults.get("src/app/page.tsx"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Route { route, evidence, .. }),
                ..
            }) if route == "/dashboard" && evidence == "next/navigation:redirect"
        ));
        assert!(matches!(
            defaults.get("src/app/legacy/page.ts"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Route { route, evidence, .. }),
                ..
            }) if route == "/pricing" && evidence == "next/navigation:permanentRedirect"
        ));
        assert!(matches!(
            defaults.get("src/app/jump/page.tsx"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Unresolved { evidence, .. }),
                ..
            }) if evidence == "next/navigation:redirect"
        ));
    }
}

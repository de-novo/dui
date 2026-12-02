//! Bounded, concrete evaluation of syntax-proven pure expressions for static asset discovery.
//! This is not a JavaScript runtime: unsupported control flow, effects, host objects and regexps
//! return `None`, and callers leave the corresponding input unresolved.
use super::{
    Files, literal,
    static_selection::{MetaRead, html_meta, meta_selector_name},
    symbol,
    syntax::{File, children, field, first, unwrap_expr},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
use tree_sitter::Node as Ast;

#[derive(Clone)]
pub(crate) enum SVal<'a> {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<SVal<'a>>),
    Object(BTreeMap<String, SVal<'a>>),
    Closure(Rc<Closure<'a>>),
    Document,
    Meta(String),
    Cache,
}

pub(crate) struct Closure<'a> {
    file: &'a File,
    node: Ast<'a>,
    env: BTreeMap<String, SVal<'a>>,
}

pub(crate) fn json_to_static(value: &Value) -> SVal<'static> {
    match value {
        Value::Null => SVal::Null,
        Value::Bool(value) => SVal::Bool(*value),
        Value::Number(value) => SVal::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => SVal::String(value.clone()),
        Value::Array(items) => SVal::Array(items.iter().map(json_to_static).collect()),
        Value::Object(fields) => SVal::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), json_to_static(value)))
                .collect(),
        ),
    }
}

pub(crate) fn static_to_json(value: &SVal<'_>) -> Option<Value> {
    match value {
        SVal::Null => Some(Value::Null),
        SVal::Bool(value) => Some(Value::Bool(*value)),
        SVal::Number(value) if value.is_finite() => {
            serde_json::Number::from_f64(*value).map(Value::Number)
        }
        SVal::String(value) => Some(Value::String(value.clone())),
        SVal::Array(items) => items
            .iter()
            .map(static_to_json)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        SVal::Object(fields) => fields
            .iter()
            .map(|(key, value)| static_to_json(value).map(|value| (key.clone(), value)))
            .collect::<Option<BTreeMap<_, _>>>()
            .map(|fields| Value::Object(fields.into_iter().collect())),
        _ => None,
    }
}

fn truthy(value: &SVal<'_>) -> bool {
    match value {
        SVal::Undefined | SVal::Null => false,
        SVal::Bool(value) => *value,
        SVal::Number(value) => *value != 0.0 && !value.is_nan(),
        SVal::String(value) => !value.is_empty(),
        _ => true,
    }
}

fn js_string(value: &SVal<'_>) -> Option<String> {
    match value {
        SVal::String(value) => Some(value.clone()),
        SVal::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        SVal::Bool(value) => Some(value.to_string()),
        SVal::Null => Some("null".into()),
        SVal::Undefined => Some("undefined".into()),
        _ => None,
    }
}

fn same(left: &SVal<'_>, right: &SVal<'_>) -> bool {
    match (left, right) {
        (SVal::Undefined, SVal::Undefined) | (SVal::Null, SVal::Null) => true,
        (SVal::Bool(a), SVal::Bool(b)) => a == b,
        (SVal::Number(a), SVal::Number(b)) => a == b,
        (SVal::String(a), SVal::String(b)) => a == b,
        _ => false,
    }
}

fn encode_uri_component(input: &str) -> String {
    let mut out = String::new();
    for byte in input.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn replace_pure(input: &str, pattern: &str, replacement: &str) -> Option<String> {
    if !(pattern.starts_with('/') && pattern.rfind('/')? > 0) {
        return Some(input.replacen(pattern, replacement, 1));
    }
    let end = pattern.rfind('/')?;
    let body = &pattern[1..end];
    let global = pattern[end + 1..].contains('g');
    if let Some(core) = body.strip_suffix("+$") {
        let literal = regex_literal_atom(core)?;
        let mut count = 0usize;
        while input.ends_with(&literal.repeat(count + 1)) {
            count += 1;
        }
        if count == 0 {
            return Some(input.into());
        }
        let cut = input.len() - literal.len() * count;
        return Some(format!("{}{}", &input[..cut], replacement));
    }
    let literal = regex_literal_atom(body)?;
    Some(if global {
        input.replace(&literal, replacement)
    } else {
        input.replacen(&literal, replacement, 1)
    })
}

fn regex_literal_atom(pattern: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let escaped = chars.next()?;
            if escaped.is_ascii_alphanumeric() {
                return None;
            }
            out.push(escaped);
        } else if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | ' ') {
            out.push(c);
        } else {
            return None;
        }
    }
    Some(out)
}

pub(crate) struct Eval<'a> {
    pub(crate) files: &'a Files,
    pub(crate) html: &'a str,
    stack: BTreeSet<String>,
}

enum Flow<'a> {
    Normal,
    Return(SVal<'a>),
}

impl<'a> Eval<'a> {
    pub(crate) fn new(files: &'a Files, html: &'a str) -> Self {
        Self {
            files,
            html,
            stack: BTreeSet::new(),
        }
    }

    pub(crate) fn string(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        env: &BTreeMap<String, SVal<'a>>,
    ) -> Option<String> {
        match self.expr(file, node, env, 0)? {
            SVal::String(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn expr(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        env: &BTreeMap<String, SVal<'a>>,
        depth: usize,
    ) -> Option<SVal<'a>> {
        if depth > 24 {
            return None;
        }
        let node = unwrap_expr(node);
        if let Some(value) = literal(file, node) {
            return Some(match value {
                Value::Null => SVal::Null,
                Value::Bool(value) => SVal::Bool(value),
                Value::Number(value) => SVal::Number(value.as_f64().unwrap_or(f64::NAN)),
                Value::String(value) => SVal::String(value),
                Value::Array(items) => SVal::Array(items.iter().map(json_to_static).collect()),
                Value::Object(fields) => SVal::Object(
                    fields
                        .iter()
                        .map(|(k, v)| (k.clone(), json_to_static(v)))
                        .collect(),
                ),
            });
        }
        match node.kind() {
            "undefined" => Some(SVal::Undefined),
            "regex" => Some(SVal::String(file.text(node).into())),
            "identifier" | "shorthand_property_identifier" => {
                self.identifier(file, file.text(node), env, depth)
            }
            "template_string" => {
                let mut out = String::new();
                for part in children(node) {
                    match part.kind() {
                        "string_fragment" | "template_chars" => out.push_str(file.text(part)),
                        "template_substitution" | "substitution" => {
                            let value = self.expr(file, first(part)?, env, depth + 1)?;
                            out.push_str(&js_string(&value)?);
                        }
                        _ => return None,
                    }
                }
                Some(SVal::String(out))
            }
            "array" => {
                let mut out = Vec::new();
                for child in children(node) {
                    if child.kind() == "spread_element" {
                        let value = self.expr(file, first(child)?, env, depth + 1)?;
                        let SVal::Array(items) = value else {
                            return None;
                        };
                        out.extend(items);
                    } else {
                        out.push(self.expr(file, child, env, depth + 1)?);
                    }
                }
                Some(SVal::Array(out))
            }
            "object" => {
                let mut out = BTreeMap::new();
                for child in children(node) {
                    match child.kind() {
                        "pair" => {
                            let key = field(child, "key")?;
                            let key = if key.kind() == "string"
                                || key.kind() == "property_identifier"
                                || key.kind() == "identifier"
                            {
                                literal(file, key)
                                    .and_then(|v| v.as_str().map(str::to_owned))
                                    .unwrap_or_else(|| {
                                        file.text(key).trim_matches(['\'', '"']).to_owned()
                                    })
                            } else {
                                return None;
                            };
                            out.insert(
                                key,
                                self.expr(file, field(child, "value")?, env, depth + 1)?,
                            );
                        }
                        "shorthand_property_identifier" => {
                            let name = file.text(child).to_owned();
                            out.insert(name.clone(), self.expr(file, child, env, depth + 1)?);
                        }
                        "spread_element" => {
                            let value = self.expr(file, first(child)?, env, depth + 1)?;
                            let SVal::Object(fields) = value else {
                                return None;
                            };
                            out.extend(fields);
                        }
                        _ => return None,
                    }
                }
                Some(SVal::Object(out))
            }
            "member_expression" | "subscript_expression" => {
                let object = self.expr(file, field(node, "object")?, env, depth + 1)?;
                let optional = field(node, "optional_chain").is_some();
                if optional && matches!(object, SVal::Null | SVal::Undefined) {
                    return Some(SVal::Undefined);
                }
                let key = if node.kind() == "member_expression" {
                    file.name(node, "property")?.to_owned()
                } else {
                    js_string(&self.expr(file, field(node, "index")?, env, depth + 1)?)?
                };
                Some(self.property(&object, &key))
            }
            "unary_expression" => {
                let op = file.name(node, "operator")?;
                let value = self.expr(
                    file,
                    field(node, "argument").or_else(|| first(node))?,
                    env,
                    depth + 1,
                )?;
                match op {
                    "!" => Some(SVal::Bool(!truthy(&value))),
                    "typeof" => Some(SVal::String(
                        match value {
                            SVal::Undefined => "undefined",
                            SVal::Null => "object",
                            SVal::Bool(_) => "boolean",
                            SVal::Number(_) => "number",
                            SVal::String(_) => "string",
                            SVal::Array(_)
                            | SVal::Object(_)
                            | SVal::Document
                            | SVal::Meta(_)
                            | SVal::Cache => "object",
                            SVal::Closure(_) => "function",
                        }
                        .into(),
                    )),
                    "-" => match value {
                        SVal::Number(n) => Some(SVal::Number(-n)),
                        _ => None,
                    },
                    "+" => match value {
                        SVal::Number(n) => Some(SVal::Number(n)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            "binary_expression" => self.binary(file, node, env, depth),
            "ternary_expression" => {
                let condition = self.expr(file, field(node, "condition")?, env, depth + 1)?;
                self.expr(
                    file,
                    if truthy(&condition) {
                        field(node, "consequence")?
                    } else {
                        field(node, "alternative")?
                    },
                    env,
                    depth + 1,
                )
            }
            "arrow_function" | "function_expression" => Some(SVal::Closure(Rc::new(Closure {
                file,
                node,
                env: env.clone(),
            }))),
            "call_expression" => self.call(file, node, env, depth),
            "new_expression" => {
                let constructor = field(node, "constructor")?;
                if constructor.kind() == "identifier"
                    && matches!(file.text(constructor), "Map" | "WeakMap" | "Set")
                {
                    Some(SVal::Cache)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn property(&mut self, object: &SVal<'a>, key: &str) -> SVal<'a> {
        match object {
            SVal::Object(fields) => fields.get(key).cloned().unwrap_or(SVal::Undefined),
            SVal::Array(items) if key == "length" => SVal::Number(items.len() as f64),
            SVal::Array(items) => key
                .parse::<usize>()
                .ok()
                .and_then(|i| items.get(i).cloned())
                .unwrap_or(SVal::Undefined),
            SVal::String(text) if key == "length" => SVal::Number(text.chars().count() as f64),
            SVal::Meta(content) if key == "content" => SVal::String(content.clone()),
            _ => SVal::Undefined,
        }
    }

    fn binary(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        env: &BTreeMap<String, SVal<'a>>,
        depth: usize,
    ) -> Option<SVal<'a>> {
        let op = file.name(node, "operator")?;
        let left = self.expr(file, field(node, "left")?, env, depth + 1)?;
        if op == "&&" {
            return if truthy(&left) {
                self.expr(file, field(node, "right")?, env, depth + 1)
            } else {
                Some(left)
            };
        }
        if op == "||" {
            return if truthy(&left) {
                Some(left)
            } else {
                self.expr(file, field(node, "right")?, env, depth + 1)
            };
        }
        let right = self.expr(file, field(node, "right")?, env, depth + 1)?;
        Some(match op {
            "??" => {
                if matches!(left, SVal::Null | SVal::Undefined) {
                    right
                } else {
                    left
                }
            }
            "+" => {
                if matches!(left, SVal::String(_)) || matches!(right, SVal::String(_)) {
                    SVal::String(format!("{}{}", js_string(&left)?, js_string(&right)?))
                } else if let (SVal::Number(a), SVal::Number(b)) = (left, right) {
                    SVal::Number(a + b)
                } else {
                    return None;
                }
            }
            "-" | "*" | "/" | "%" => {
                let (SVal::Number(a), SVal::Number(b)) = (left, right) else {
                    return None;
                };
                SVal::Number(match op {
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    _ => a % b,
                })
            }
            "===" => SVal::Bool(same(&left, &right)),
            "!==" => SVal::Bool(!same(&left, &right)),
            "==" => SVal::Bool(same(&left, &right)),
            "!=" => SVal::Bool(!same(&left, &right)),
            ">" | ">=" | "<" | "<=" => {
                let (SVal::Number(a), SVal::Number(b)) = (left, right) else {
                    return None;
                };
                SVal::Bool(match op {
                    ">" => a > b,
                    ">=" => a >= b,
                    "<" => a < b,
                    _ => a <= b,
                })
            }
            _ => return None,
        })
    }

    fn identifier(
        &mut self,
        file: &'a File,
        name: &'a str,
        env: &BTreeMap<String, SVal<'a>>,
        depth: usize,
    ) -> Option<SVal<'a>> {
        if name == "undefined" {
            return Some(SVal::Undefined);
        }
        if name == "document" {
            return Some(SVal::Document);
        }
        if let Some(value) = env.get(name) {
            return Some(value.clone());
        }
        if self.stack.contains(name) || depth > 20 {
            return None;
        }
        let (target, export) = symbol(self.files, file, name)?;
        let key = format!("{}#{export}", target.path);
        if !self.stack.insert(key.clone()) {
            return None;
        }
        let out = self.module_value(target, export, depth + 1);
        self.stack.remove(&key);
        out
    }

    fn module_value(&mut self, file: &'a File, name: &str, depth: usize) -> Option<SVal<'a>> {
        for declaration in file.declarations() {
            if file.name(declaration, "name") != Some(name) {
                continue;
            }
            match declaration.kind() {
                "function_declaration" => {
                    return Some(SVal::Closure(Rc::new(Closure {
                        file,
                        node: declaration,
                        env: BTreeMap::new(),
                    })));
                }
                "variable_declarator" => {
                    let value = unwrap_expr(field(declaration, "value")?);
                    if matches!(value.kind(), "arrow_function" | "function_expression") {
                        return Some(SVal::Closure(Rc::new(Closure {
                            file,
                            node: value,
                            env: BTreeMap::new(),
                        })));
                    }
                    return self.expr(file, value, &BTreeMap::new(), depth + 1);
                }
                _ => return None,
            }
        }
        None
    }

    fn call(
        &mut self,
        file: &'a File,
        node: Ast<'a>,
        env: &BTreeMap<String, SVal<'a>>,
        depth: usize,
    ) -> Option<SVal<'a>> {
        let function = field(node, "function")?;
        let args = children(field(node, "arguments")?)
            .into_iter()
            .map(|arg| self.expr(file, arg, env, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        if function.kind() == "identifier" {
            match file.text(function) {
                "encodeURIComponent" if args.len() == 1 => {
                    return Some(SVal::String(encode_uri_component(&js_string(&args[0])?)));
                }
                "String" if args.len() == 1 => return Some(SVal::String(js_string(&args[0])?)),
                "Boolean" if args.len() == 1 => return Some(SVal::Bool(truthy(&args[0]))),
                "Number" if args.len() == 1 => {
                    return match &args[0] {
                        SVal::Number(n) => Some(SVal::Number(*n)),
                        SVal::String(s) => s.parse::<f64>().ok().map(SVal::Number),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        if function.kind() == "member_expression" {
            let receiver = self.expr(file, field(function, "object")?, env, depth + 1)?;
            let property = file.name(function, "property")?;
            if field(function, "optional_chain").is_some()
                && matches!(receiver, SVal::Null | SVal::Undefined)
            {
                return Some(SVal::Undefined);
            }
            if matches!(receiver, SVal::Document) && property == "querySelector" && args.len() == 1
            {
                let SVal::String(selector) = &args[0] else {
                    return None;
                };
                return self.meta_query(selector);
            }
            if let Some(value) = self.builtin_method(&receiver, property, &args) {
                return Some(value);
            }
            if matches!(receiver, SVal::Cache) && matches!(property, "get" | "set" | "has") {
                return Some(if property == "has" {
                    SVal::Bool(false)
                } else {
                    SVal::Undefined
                });
            }
        }
        let callee = self.expr(file, function, env, depth + 1)?;
        let SVal::Closure(closure) = callee else {
            return None;
        };
        self.invoke(&closure, args, depth + 1)
    }

    fn builtin_method(
        &mut self,
        receiver: &SVal<'a>,
        property: &str,
        args: &[SVal<'a>],
    ) -> Option<SVal<'a>> {
        match (receiver, property, args) {
            (SVal::String(input), "trim", []) => Some(SVal::String(input.trim().into())),
            (SVal::String(input), "replace", [pattern, replacement]) => Some(SVal::String(
                replace_pure(input, &js_string(pattern)?, &js_string(replacement)?)?,
            )),
            (SVal::String(input), "startsWith" | "endsWith" | "includes", [prefix]) => {
                let prefix = js_string(prefix)?;
                Some(SVal::Bool(match property {
                    "startsWith" => input.starts_with(&prefix),
                    "endsWith" => input.ends_with(&prefix),
                    _ => input.contains(&prefix),
                }))
            }
            (SVal::Array(items), "slice", rest) if rest.len() <= 2 => {
                let len = items.len() as isize;
                let num = |v: &SVal<'_>| match v {
                    SVal::Number(n) => Some(*n as isize),
                    _ => None,
                };
                let start = rest.first().map(num).unwrap_or(Some(0))?;
                let start = if start < 0 {
                    (len + start).max(0)
                } else {
                    start.min(len)
                } as usize;
                let end = rest.get(1).map(num).unwrap_or(Some(len))?;
                let end = if end < 0 {
                    (len + end).max(0)
                } else {
                    end.min(len)
                } as usize;
                Some(SVal::Array(if end > start {
                    items[start..end].to_vec()
                } else {
                    vec![]
                }))
            }
            (
                SVal::Array(items),
                "find" | "map" | "filter" | "every" | "some",
                [SVal::Closure(callback)],
            ) => {
                let mut out = Vec::new();
                for item in items {
                    let result = self.invoke(callback, vec![item.clone()], 0)?;
                    match property {
                        "find" if truthy(&result) => return Some(item.clone()),
                        "map" => out.push(result),
                        "filter" if truthy(&result) => out.push(item.clone()),
                        "every" if !truthy(&result) => return Some(SVal::Bool(false)),
                        "some" if truthy(&result) => return Some(SVal::Bool(true)),
                        _ => {}
                    }
                }
                match property {
                    "find" => Some(SVal::Undefined),
                    "map" | "filter" => Some(SVal::Array(out)),
                    "every" => Some(SVal::Bool(true)),
                    "some" => Some(SVal::Bool(false)),
                    _ => None,
                }
            }
            (SVal::Object(fields), "keys", []) => Some(SVal::Array(
                fields.keys().cloned().map(SVal::String).collect(),
            )),
            (SVal::Object(fields), "values", []) => {
                Some(SVal::Array(fields.values().cloned().collect()))
            }
            _ => None,
        }
    }

    fn invoke(
        &mut self,
        closure: &Rc<Closure<'a>>,
        args: Vec<SVal<'a>>,
        depth: usize,
    ) -> Option<SVal<'a>> {
        if depth > 24 {
            return None;
        }
        let mut env = closure.env.clone();
        let parameters = children(field(closure.node, "parameters")?);
        for (index, parameter) in parameters.into_iter().enumerate() {
            let parameter = if parameter.kind() == "identifier" {
                parameter
            } else {
                field(parameter, "pattern").filter(|p| p.kind() == "identifier")?
            };
            env.insert(
                closure.file.text(parameter).to_owned(),
                args.get(index).cloned().unwrap_or(SVal::Undefined),
            );
        }
        let body = field(closure.node, "body")?;
        if body.kind() == "statement_block" {
            match self.statements(closure.file, children(body), &mut env, depth + 1)? {
                Flow::Return(value) => Some(value),
                Flow::Normal => Some(SVal::Undefined),
            }
        } else {
            self.expr(closure.file, body, &env, depth + 1)
        }
    }

    fn statements(
        &mut self,
        file: &'a File,
        statements: Vec<Ast<'a>>,
        env: &mut BTreeMap<String, SVal<'a>>,
        depth: usize,
    ) -> Option<Flow<'a>> {
        if depth > 24 || statements.len() > 64 {
            return None;
        }
        // Function declarations are hoisted in the subset; their captured environment is the
        // immutable declaration-time environment. Mutable captures are outside the subset.
        for statement in &statements {
            if statement.kind() == "function_declaration"
                && let Some(name) = file.name(*statement, "name")
            {
                env.insert(
                    name.to_owned(),
                    SVal::Closure(Rc::new(Closure {
                        file,
                        node: *statement,
                        env: env.clone(),
                    })),
                );
            }
        }
        for statement in statements {
            match statement.kind() {
                "function_declaration" => {}
                "lexical_declaration" | "variable_declaration" => {
                    for declarator in children(statement) {
                        if declarator.kind() != "variable_declarator" {
                            return None;
                        }
                        let pattern = field(declarator, "name")?;
                        if pattern.kind() != "identifier" {
                            return None;
                        }
                        let value = field(declarator, "value")
                            .map_or(Ok(SVal::Undefined), |value| {
                                self.expr(file, value, env, depth + 1).ok_or(())
                            })
                            .ok()?;
                        env.insert(file.text(pattern).to_owned(), value);
                    }
                }
                "return_statement" => {
                    let value = first(statement)
                        .map_or(Ok(SVal::Undefined), |value| {
                            self.expr(file, value, env, depth + 1).ok_or(())
                        })
                        .ok()?;
                    return Some(Flow::Return(value));
                }
                "if_statement" => {
                    let condition =
                        self.expr(file, field(statement, "condition")?, env, depth + 1)?;
                    let branch = if truthy(&condition) {
                        field(statement, "consequence")?
                    } else if let Some(alternative) = field(statement, "alternative") {
                        alternative
                    } else {
                        continue;
                    };
                    let statements = if branch.kind() == "statement_block" {
                        children(branch)
                    } else {
                        vec![branch]
                    };
                    if let Flow::Return(value) =
                        self.statements(file, statements, env, depth + 1)?
                    {
                        return Some(Flow::Return(value));
                    }
                }
                "expression_statement" => {
                    let expression = unwrap_expr(first(statement)?);
                    if expression.kind() == "assignment_expression"
                        && field(expression, "left").is_some_and(|left| left.kind() == "identifier")
                    {
                        let value = self.expr(file, field(expression, "right")?, env, depth + 1)?;
                        env.insert(file.text(field(expression, "left")?).to_owned(), value);
                    } else if expression.kind() == "call_expression"
                        && let Some(function) = field(expression, "function")
                        && function.kind() == "member_expression"
                        && self
                            .expr(file, field(function, "object")?, env, depth + 1)
                            .is_some_and(|v| matches!(v, SVal::Cache))
                        && matches!(file.name(function, "property"), Some("set" | "add"))
                    {
                        for argument in children(field(expression, "arguments")?) {
                            self.expr(file, argument, env, depth + 1)?;
                        }
                    } else {
                        return None;
                    }
                }
                "empty_statement" => {}
                _ => return None,
            }
        }
        Some(Flow::Normal)
    }

    /// Evaluate a browser `document.querySelector('meta[name="…"]')` read against the entry HTML.
    pub(crate) fn meta_query(&self, selector: &str) -> Option<SVal<'a>> {
        let name = meta_selector_name(selector)?;
        match html_meta(self.html, &name) {
            MetaRead::Value(value) => Some(SVal::Meta(value)),
            MetaRead::Absent | MetaRead::Competing => Some(SVal::Null),
        }
    }
}

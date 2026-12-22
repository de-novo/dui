//! Lower syntax into the model's node tree without running expressions or handlers.
use crate::{
    declared_types::unknown,
    registry_package::{
        ClassHelperRule, ComponentStateRule, RegistryPackages, component_state_rules,
    },
    style,
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// The presence role a component-state rule assigns to an export of its module. A namespace
/// prefix (`{symbol}.`) is required when the rule targets a namespaced export and is stripped
/// before looking up the part name.
fn component_state_part<'a>(rule: &'a ComponentStateRule, export: &str) -> Option<&'a str> {
    let part = match &rule.symbol {
        Some(symbol) => export
            .strip_prefix(symbol.as_str())
            .and_then(|rest| rest.strip_prefix('.'))?,
        None => export,
    };
    rule.parts
        .iter()
        .find(|(_, exports)| exports.iter().any(|name| name == part))
        .map(|(role, _)| role.as_str())
}

fn component_state_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:open", rule.id)
}

fn component_state_value_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:value", rule.id)
}

fn component_state_force_mount_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:force-mount", rule.id)
}

pub struct Context<'a> {
    pub file: &'a File,
    pub component: Option<Ast<'a>>,
    pub catalog_preview: Option<&'a crate::catalog_preview::Preview>,
    pub message_catalog: Option<&'a crate::message_namespace::Catalog>,
    pub files: &'a Files,
    pub slots: &'a [m::Slot],
    pub props_object: Option<&'a str>,
    pub class_render: bool,
    pub signatures: &'a BTreeMap<String, Vec<m::Slot>>,
    pub modules: style::modules::Bindings<'a>,
    pub stylesheet_needs_build: bool,
    pub built: Option<&'a style::built::Sheet<'a>>,
    pub sources: &'a [style::built::Sheet<'a>],
    pub items: Vec<(String, String, Vec<String>)>,
    pub item_types: BTreeMap<String, m::TypeRef>,
    pub table_template: bool,
    pub bindings: Vec<std::collections::BTreeSet<String>>,
    pub constants: BTreeMap<String, serde_json::Value>,
    /// JSX const initializers currently being lowered, so a missed cycle cannot recurse.
    pub jsx_const_uses: Vec<usize>,
    pub model: &'a mut m::SourceModel,
    pub pending_diagnostics: std::cell::RefCell<Vec<m::Diagnostic>>,
    pub registry: Option<&'a RegistryPackages>,
    pub use_render_rule: Option<String>,
}
fn external_export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
}

fn external_barrel_export(
    files: &Files,
    file: &File,
    export_name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth >= 12 {
        return None;
    }
    if let Some(local) = file.exported(export_name) {
        return external_wrapper(files, file, local, depth + 1);
    }
    for statement in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "export_statement")
    {
        let Some(source) = field(statement, "source") else {
            continue;
        };
        let request = external_export_text(file.text(source));
        let local_target = file
            .reexports
            .get(request)
            .filter(|module| !module.contains("node_modules/"))
            .and_then(|module| files.get(module));
        let clause = children(statement)
            .into_iter()
            .find(|node| node.kind() == "export_clause");
        if let Some(clause) = clause {
            for specifier in children(clause) {
                if specifier.kind() != "export_specifier" {
                    continue;
                }
                let Some(local) = field(specifier, "name") else {
                    continue;
                };
                let exported = field(specifier, "alias")
                    .map(|alias| external_export_text(file.text(alias)))
                    .unwrap_or_else(|| external_export_text(file.text(local)));
                if exported == export_name {
                    let original = external_export_text(file.text(local));
                    if let Some(target) = local_target {
                        return external_barrel_export(files, target, original, depth + 1);
                    }
                    if !request.starts_with('.')
                        && !request.starts_with('/')
                        && !request.starts_with("@/")
                    {
                        return Some((request.to_owned(), original.to_owned()));
                    }
                    return None;
                }
            }
        } else if export_name != "default"
            && statement
                .children(&mut statement.walk())
                .any(|node| node.kind() == "*")
            && let Some(target) = local_target
            && let Some(found) = external_barrel_export(files, target, export_name, depth + 1)
        {
            return Some(found);
        }
    }
    None
}

/// Follow module-scope constants and local barrel re-exports only. A module element records the
/// external boundary and authored children without attributing React context semantics to an opaque
/// export.
fn external_wrapper(
    files: &Files,
    file: &File,
    name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth >= 12 {
        return None;
    }
    if let Some((base, member)) = name.rsplit_once('.') {
        let (module, export) = external_wrapper(files, file, base, depth + 1)?;
        return Some((
            module,
            if export == "*" {
                member.to_owned()
            } else {
                format!("{export}.{member}")
            },
        ));
    }
    if let Some((module, export)) = file.bindings.get(name) {
        if !files.contains_key(module) {
            if module.starts_with('.') || module.starts_with('/') || module.starts_with("@/") {
                return None;
            }
            return Some((module.clone(), export.clone()));
        }
        if let Some(target) = files.get(module)
            && !module.contains("node_modules/")
            && let Some(resolved) = external_barrel_export(files, target, export, depth + 1)
        {
            return Some(resolved);
        }
        let (target, local) = symbol(files, file, name)?;
        return external_wrapper(files, target, local, depth + 1);
    }
    let decl = file
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "variable_declarator" && file.name(*n, "name") == Some(name))?;
    if decl.parent()?.child(0)?.kind() != "const" {
        return None;
    }
    let mut value = unwrap_expr(field(decl, "value")?);
    let mut members = Vec::new();
    while value.kind() == "member_expression" {
        if field(value, "optional_chain").is_some() || members.len() + depth >= 12 {
            return None;
        }
        let property = field(value, "property")?;
        if property.kind() != "property_identifier" {
            return None;
        }
        members.push(file.text(property));
        value = unwrap_expr(field(value, "object")?);
    }
    if value.kind() != "identifier" {
        return None;
    }
    let (module, mut export) = external_wrapper(files, file, file.text(value), depth + 1)?;
    for member in members.into_iter().rev() {
        if export == "*" {
            export = member.to_owned();
        } else {
            export.push('.');
            export.push_str(member);
        }
    }
    Some((module, export))
}

fn object_property<'a>(file: &File, object: Ast<'a>, wanted: &str) -> Option<Ast<'a>> {
    for child in children(object) {
        match child.kind() {
            "pair" => {
                if object_key(file, field(child, "key")?).as_deref() == Some(wanted)
                    && let Some(value) = field(child, "value")
                {
                    return Some(value);
                }
            }
            "shorthand_property_identifier" if file.text(child) == wanted => return Some(child),
            _ => {}
        }
    }
    None
}

fn attr<'a>(f: &File, tag: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(tag)
        .into_iter()
        .filter(|n| n.kind() == "jsx_attribute")
        .find(|n| first(*n).is_some_and(|k| f.text(k) == key))
        .and_then(|n| children(n).get(1).copied())
}
fn tag(n: Ast<'_>) -> Ast<'_> {
    field(n, "open_tag").unwrap_or(n)
}

fn mentions_identifier(file: &File, node: Ast<'_>, name: &str) -> bool {
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
        && file.text(node) == name
    {
        return true;
    }
    children(node)
        .into_iter()
        .any(|child| mentions_identifier(file, child, name))
}

fn pattern_binds_name(file: &File, node: Ast<'_>, name: &str) -> bool {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => file.text(node) == name,
        "member_expression" | "subscript_expression" | "property_identifier" => false,
        _ => children(node)
            .into_iter()
            .any(|child| pattern_binds_name(file, child, name)),
    }
}

pub(crate) fn object_key(file: &File, key: Ast<'_>) -> Option<String> {
    let raw = file.text(key);
    match key.kind() {
        "property_identifier" | "private_property_identifier" | "number" => Some(raw.into()),
        "string" => serde_json::from_str::<String>(raw).ok().or_else(|| {
            raw.strip_prefix('\'')
                .and_then(|v| v.strip_suffix('\''))
                .map(str::to_owned)
        }),
        _ => None,
    }
}

/// Parse a closed literal tree. Objects may spread other closed literal objects; duplicate keys
/// follow JavaScript's last-write-wins object semantics. No calls, arithmetic or references run.
pub(crate) fn static_literal(file: &File, node: Ast<'_>) -> Option<serde_json::Value> {
    let n = unwrap_expr(node);
    if let Some(value) = crate::symbols::literal(file, n) {
        return Some(value);
    }
    match n.kind() {
        "array" => {
            let mut out = Vec::new();
            for child in children(n) {
                if child.kind() == "spread_element" {
                    let value = static_literal(file, first(child)?)?;
                    out.extend(value.as_array()?.iter().cloned());
                } else {
                    out.push(static_literal(file, child)?);
                }
            }
            Some(out.into())
        }
        "object" => {
            let mut out = serde_json::Map::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(file, key))?;
                        let value = field(child, "value").and_then(|v| static_literal(file, v))?;
                        out.insert(key, value);
                    }
                    "spread_element" => {
                        let value = static_literal(file, first(child)?)?;
                        for (key, value) in value.as_object()? {
                            out.insert(key.clone(), value.clone());
                        }
                    }
                    "shorthand_property_identifier" => return None,
                    _ => return None,
                }
            }
            Some(out.into())
        }
        "unary_expression" if file.name(n, "operator") == Some("-") => {
            let value = static_literal(file, field(n, "argument")?)?;
            value.as_f64().map(|v| (-v).into())
        }
        _ => None,
    }
}

fn static_path(value: &serde_json::Value, path: &[String]) -> Option<serde_json::Value> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current.clone())
}

fn truthy_json(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(value) => *value,
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|v| v != 0.),
        serde_json::Value::String(value) => !value.is_empty(),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => true,
    }
}

fn plus_json(left: serde_json::Value, right: serde_json::Value) -> Option<serde_json::Value> {
    if left.is_string() || right.is_string() {
        let text = |value: serde_json::Value| -> Option<String> {
            match value {
                serde_json::Value::String(value) => Some(value),
                serde_json::Value::Number(value) => Some(value.to_string()),
                serde_json::Value::Bool(value) => Some(value.to_string()),
                _ => None,
            }
        };
        return Some((text(left)? + &text(right)?).into());
    }
    Some((left.as_f64()? + right.as_f64()?).into())
}
fn object_pair<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    pair_entries(file, object)
        .into_iter()
        .find_map(|(name, value)| (name == key).then_some(value))
}

fn pair_entries<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    children(object)
        .into_iter()
        .filter(|node| node.kind() == "pair")
        .filter_map(|node| {
            Some((
                object_key(file, field(node, "key")?)?,
                field(node, "value")?,
            ))
        })
        .collect()
}

fn object_entries<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    children(object)
        .into_iter()
        .filter_map(|node| {
            if node.kind() == "pair" {
                Some((
                    object_key(file, field(node, "key")?)?,
                    field(node, "value")?,
                ))
            } else if node.kind() == "shorthand_property_identifier" {
                Some((file.text(node).to_owned(), node))
            } else {
                None
            }
        })
        .collect()
}

fn strip_type_assertion(mut n: Ast<'_>) -> Ast<'_> {
    while matches!(n.kind(), "as_expression" | "satisfies_expression") {
        let Some(child) = first(n) else { break };
        n = child;
    }
    n
}

fn static_number(value: &serde_json::Value) -> Option<f64> {
    value.as_f64()
}

fn static_bool(value: &serde_json::Value) -> bool {
    truthy_json(value)
}

fn eval_static(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    depth: usize,
) -> Option<serde_json::Value> {
    if depth >= 16 {
        return None;
    }
    let n = strip_type_assertion(unwrap_expr(node));
    if let Some(value) = literal(file, n) {
        return Some(value);
    }
    match n.kind() {
        "array" => {
            let mut out = Vec::new();
            for child in children(n) {
                if child.kind() == "spread_element" {
                    let value = eval_static(files, file, first(child)?, depth + 1)?;
                    out.extend(value.as_array()?.iter().cloned());
                } else {
                    out.push(eval_static(files, file, child, depth + 1)?);
                }
            }
            Some(out.into())
        }
        "object" => {
            let mut out = serde_json::Map::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(file, key))?;
                        let value = eval_static(files, file, field(child, "value")?, depth + 1)?;
                        out.insert(key, value);
                    }
                    "spread_element" => {
                        let value = eval_static(files, file, first(child)?, depth + 1)?;
                        for (key, value) in value.as_object()? {
                            out.insert(key.clone(), value.clone());
                        }
                    }
                    "shorthand_property_identifier" => {
                        let key = file.text(child).to_owned();
                        let value = eval_static(files, file, child, depth + 1)?;
                        out.insert(key, value);
                    }
                    _ => return None,
                }
            }
            Some(out.into())
        }
        "identifier" | "shorthand_property_identifier" => {
            let name = file.text(n);
            if let Some(declarator) = find_declarator(file, file.tree.root_node(), name)
                && crate::declaration_is_immutable(file, declarator, name)
                && let Some(value) = field(declarator, "value")
            {
                return eval_static(files, file, value, depth + 1);
            }
            let (target, export) = symbol(files, file, name)?;
            let declarator = find_declarator(target, target.tree.root_node(), export)?;
            if !crate::declaration_is_immutable(target, declarator, export) {
                return None;
            }
            eval_static(files, target, field(declarator, "value")?, depth + 1)
        }
        "member_expression" => {
            let object = eval_static(files, file, field(n, "object")?, depth + 1)?;
            let property = file.name(n, "property")?;
            object.get(property).cloned()
        }
        "subscript_expression" => {
            let object = eval_static(files, file, field(n, "object")?, depth + 1)?;
            let index = eval_static(files, file, field(n, "index")?, depth + 1)?;
            if let Some(key) = index.as_str() {
                object.get(key).cloned()
            } else if let Some(index) = index.as_u64() {
                object.get(index as usize).cloned()
            } else {
                None
            }
        }
        "unary_expression" => {
            let value = eval_static(files, file, field(n, "argument")?, depth + 1)?;
            match file.name(n, "operator")? {
                "!" => Some((!static_bool(&value)).into()),
                "-" => static_number(&value).map(|value| (-value).into()),
                "+" => static_number(&value).map(|value| value.into()),
                _ => None,
            }
        }
        "binary_expression" => {
            let left = eval_static(files, file, field(n, "left")?, depth + 1)?;
            let operator = file.name(n, "operator")?;
            if operator == "&&" {
                return if static_bool(&left) {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                } else {
                    Some(left)
                };
            }
            if operator == "||" {
                return if static_bool(&left) {
                    Some(left)
                } else {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                };
            }
            if operator == "??" {
                return if left.is_null() {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                } else {
                    Some(left)
                };
            }
            let right = eval_static(files, file, field(n, "right")?, depth + 1)?;
            match operator {
                "+" => plus_json(left, right),
                "-" | "*" | "/" | "%" => {
                    let a = static_number(&left)?;
                    let b = static_number(&right)?;
                    let value = match operator {
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        _ => a % b,
                    };
                    serde_json::Number::from_f64(value).map(serde_json::Value::Number)
                }
                "===" => Some((left == right).into()),
                "!==" => Some((left != right).into()),
                ">" | ">=" | "<" | "<=" => {
                    let a = static_number(&left)?;
                    let b = static_number(&right)?;
                    Some(
                        (match operator {
                            ">" => a > b,
                            ">=" => a >= b,
                            "<" => a < b,
                            _ => a <= b,
                        })
                        .into(),
                    )
                }
                _ => None,
            }
        }
        "ternary_expression" => {
            let condition = eval_static(files, file, field(n, "condition")?, depth + 1)?;
            eval_static(
                files,
                file,
                field(
                    n,
                    if static_bool(&condition) {
                        "consequence"
                    } else {
                        "alternative"
                    },
                )?,
                depth + 1,
            )
        }
        _ => None,
    }
}

// Restrict substitutions to a prior const in this exact statement block. Crossing
// a callback or another lexical scope could capture a shadowing parameter.
pub(super) fn enclosing_const<'a>(file: &File, reference: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut ancestor = reference.parent()?;
    loop {
        match ancestor.kind() {
            "statement_block" => break,
            "arrow_function" | "function_expression" | "function_declaration" => return None,
            _ => ancestor = ancestor.parent()?,
        }
    }
    children(ancestor)
        .into_iter()
        .take_while(|statement| statement.end_byte() <= reference.start_byte())
        .filter(|statement| {
            statement.kind() == "lexical_declaration"
                && statement
                    .child(0)
                    .is_some_and(|token| token.kind() == "const")
        })
        .flat_map(children)
        .find(|declaration| file.name(*declaration, "name") == Some(name))
        .and_then(|declaration| field(declaration, "value"))
        .map(unwrap_expr)
}

fn find_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|n| file.text(n) == name)
        {
            return Some(node);
        }
        pending.extend(children(node));
    }
    None
}

#[derive(Clone, Debug)]
struct ProjectClassMerge {
    rule: String,
    package: String,
    theme: Option<BTreeMap<String, Vec<String>>>,
}

#[derive(Clone, Debug)]
struct ProjectClassHelper {
    clsx_rule: String,
    clsx_package: String,
    merge: Option<ProjectClassMerge>,
}

/// A simple positional parameter. Destructured parameters are rejected because substituting
/// them would require aliasing object and array patterns through control flow.
fn parameter_binding(file: &File, node: Ast<'_>) -> Option<(String, bool, bool)> {
    if node.kind() == "identifier" {
        return Some((file.text(node).to_owned(), false, false));
    }
    if !matches!(
        node.kind(),
        "required_parameter" | "optional_parameter" | "rest_parameter"
    ) {
        return None;
    }
    let pattern = field(node, "pattern").or_else(|| {
        children(node).into_iter().find(|child| {
            matches!(
                child.kind(),
                "identifier" | "object_pattern" | "array_pattern"
            )
        })
    })?;
    if field(node, "value").is_some() {
        return None;
    }
    let rest = node.kind() == "rest_parameter" || pattern.kind() == "rest_pattern";
    let name = if pattern.kind() == "rest_pattern" {
        first(pattern).filter(|inner| inner.kind() == "identifier")?
    } else {
        pattern
    };
    (name.kind() == "identifier").then(|| {
        (
            file.text(name).to_owned(),
            rest,
            node.kind() == "optional_parameter",
        )
    })
}

type ProjectFunctionParam = (String, bool, bool);

/// The body of a single-expression project function. A statement body must contain exactly
/// one return statement; this is a substitution boundary, not general control-flow evaluation.
fn project_function_parts<'a>(
    file: &'a File,
    name: &str,
) -> Option<(Vec<ProjectFunctionParam>, Ast<'a>)> {
    let function = file.declarations().into_iter().find_map(|declaration| {
        if file.name(declaration, "name") != Some(name) {
            return None;
        }
        match declaration.kind() {
            "function_declaration" | "function_expression" | "arrow_function" => Some(declaration),
            "variable_declarator" => {
                let value = unwrap_expr(field(declaration, "value")?);
                matches!(value.kind(), "arrow_function" | "function_expression").then_some(value)
            }
            _ => None,
        }
    })?;
    let parameters = children(field(function, "parameters")?)
        .into_iter()
        .map(|parameter| parameter_binding(file, parameter))
        .collect::<Option<Vec<_>>>()?;
    let body = field(function, "body")?;
    let expression = if body.kind() == "statement_block" {
        let statements = children(body);
        let [statement] = statements.as_slice() else {
            return None;
        };
        (statement.kind() == "return_statement").then(|| first(*statement))??
    } else {
        body
    };
    Some((parameters, unwrap_expr(expression)))
}

struct SwitchFunctionParts<'a> {
    parameters: Vec<(String, bool, bool)>,
    discriminant: Ast<'a>,
    cases: Vec<(serde_json::Value, Ast<'a>)>,
    default: Option<Ast<'a>>,
}

fn single_return_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    if statement.kind() == "return_statement" {
        return first(statement).map(unwrap_expr);
    }
    if statement.kind() == "statement_block" {
        let statements = children(statement);
        let [statement] = statements.as_slice() else {
            return None;
        };
        return single_return_expression(*statement);
    }
    None
}

/// A function whose whole body is one exhaustive-by-source switch of single-return
/// cases. This is still a substitution boundary: no loops, mutation, or fallthrough.
fn project_switch_function_parts<'a>(
    file: &'a File,
    name: &str,
) -> Option<SwitchFunctionParts<'a>> {
    let function = file.declarations().into_iter().find_map(|declaration| {
        if file.name(declaration, "name") != Some(name) {
            return None;
        }
        match declaration.kind() {
            "function_declaration" | "function_expression" | "arrow_function" => Some(declaration),
            "variable_declarator" => {
                let value = unwrap_expr(field(declaration, "value")?);
                matches!(value.kind(), "arrow_function" | "function_expression").then_some(value)
            }
            _ => None,
        }
    })?;
    let parameters = children(field(function, "parameters")?)
        .into_iter()
        .map(|parameter| parameter_binding(file, parameter))
        .collect::<Option<Vec<_>>>()?;
    let body = children(field(function, "body")?);
    let [statement] = body.as_slice() else {
        return None;
    };
    if statement.kind() != "switch_statement" {
        return None;
    }
    let discriminant = field(*statement, "value").map(unwrap_expr)?;
    let mut cases = Vec::new();
    let mut default = None;
    for clause in children(field(*statement, "body")?) {
        match clause.kind() {
            "switch_case" => {
                let value = literal(file, field(clause, "value")?)?;
                let returned = single_return_expression(field(clause, "body")?)?;
                cases.push((value, returned));
            }
            "switch_default" => {
                if default.is_some() {
                    return None;
                }
                default = Some(single_return_expression(field(clause, "body")?)?);
            }
            _ => return None,
        }
    }
    if cases.is_empty() {
        return None;
    }
    Some(SwitchFunctionParts {
        parameters,
        discriminant,
        cases,
        default,
    })
}

fn is_rest_input_reference(file: &File, node: Ast<'_>, input: &str) -> bool {
    let node = unwrap_expr(node);
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return file.text(node) == input;
    }
    node.kind() == "spread_element"
        && first(node).is_some_and(|inner| {
            let inner = unwrap_expr(inner);
            matches!(inner.kind(), "identifier" | "shorthand_property_identifier")
                && file.text(inner) == input
        })
}

fn registry_import(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    node: Ast<'_>,
) -> Option<(ClassHelperRule, String)> {
    if node.kind() != "identifier" {
        return None;
    }
    let (module, export) = file.bindings.get(file.text(node))?;
    let (module, export) = registry_export_target(files, module, export, 0)?;
    let (rule, package) = registry.class_helper_rule(&file.path, &module, &export)?;
    Some((rule.clone(), package))
}

/// Static `extendTailwindMerge({ extend: { theme } })` configuration. Other extension
/// knobs are deliberately unsupported here: treating them as absent would be unsound.
fn extended_tailwind_merge(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    local: &str,
) -> Option<(ClassHelperRule, String, BTreeMap<String, Vec<String>>)> {
    if file.bindings.contains_key(local) {
        return None;
    }
    let factory = find_declarator(file, file.tree.root_node(), local)
        .and_then(|node| field(node, "value"))
        .map(unwrap_expr)
        .filter(|value| value.kind() == "call_expression")?;
    let callee = field(factory, "function")?;
    let (rule, package) = registry_import(files, registry, file, callee)?;
    if rule.helper != "tailwindMergeFactory" {
        return None;
    }
    let arguments = children(field(factory, "arguments")?);
    let [config_node] = arguments.as_slice() else {
        return None;
    };
    let config = eval_static(files, file, *config_node, 0)?;
    let config = config.as_object()?;
    if config.keys().any(|key| key != "extend") {
        return None;
    }
    let mut theme = BTreeMap::new();
    if let Some(extend) = config.get("extend") {
        let extend = extend.as_object()?;
        if extend.keys().any(|key| key != "theme") {
            return None;
        }
        if let Some(theme_value) = extend.get("theme") {
            for (scale, values) in theme_value.as_object()? {
                let values = values
                    .as_array()?
                    .iter()
                    .map(|value| value.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()?;
                theme.insert(scale.clone(), values);
            }
        }
    }
    Some((rule, package, theme))
}

/// Recognise the documented project-local composition `cn(...inputs)` whose body is
/// exactly `clsx(inputs)` or `twMerge(clsx(inputs))`. The project function itself is
/// not executed; the emitted expression is the versioned composition of the installed
/// registry helpers it forwards to.
fn project_class_helper(
    files: &Files,
    registry: &RegistryPackages,
    file: &File,
    name: &str,
) -> Option<ProjectClassHelper> {
    let (target, export) = symbol(files, file, name)?;
    let (parameters, body) = project_function_parts(target, export)?;
    let [(input, rest, _)] = parameters.as_slice() else {
        return None;
    };
    if !rest || body.kind() != "call_expression" {
        return None;
    }
    let function = field(body, "function")?;
    let arguments = children(field(body, "arguments")?);
    if let Some((clsx_rule, clsx_package)) = registry_import(files, registry, target, function)
        && clsx_rule.helper == "clsx"
        && arguments.len() == 1
        && is_rest_input_reference(target, arguments[0], input)
    {
        return Some(ProjectClassHelper {
            clsx_rule: clsx_rule.id,
            clsx_package,
            merge: None,
        });
    }

    let [inner] = arguments.as_slice() else {
        return None;
    };
    let inner = unwrap_expr(*inner);
    if inner.kind() != "call_expression" {
        return None;
    }
    let inner_function = field(inner, "function")?;
    let inner_arguments = children(field(inner, "arguments")?);
    let (clsx_rule, clsx_package) = registry_import(files, registry, target, inner_function)?;
    if clsx_rule.helper != "clsx"
        || inner_arguments.len() != 1
        || !is_rest_input_reference(target, inner_arguments[0], input)
    {
        return None;
    }
    if function.kind() != "identifier" {
        return None;
    }
    let local = target.text(function);
    let merge = if let Some((merge_rule, merge_package)) =
        registry_import(files, registry, target, function)
    {
        if merge_rule.helper != "tailwindMerge" {
            return None;
        }
        ProjectClassMerge {
            rule: merge_rule.id,
            package: merge_package,
            theme: None,
        }
    } else {
        let (merge_rule, merge_package, theme) =
            extended_tailwind_merge(files, registry, target, local)?;
        ProjectClassMerge {
            rule: merge_rule.id,
            package: merge_package,
            theme: Some(theme),
        }
    };
    Some(ProjectClassHelper {
        clsx_rule: clsx_rule.id,
        clsx_package,
        merge: Some(merge),
    })
}

fn join_classes(parts: impl IntoIterator<Item = String>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Default)]
struct UseRenderProps<'tree> {
    values: BTreeMap<String, m::Expr>,
    /// Ordered object-spread sources up to the final run of explicit properties.
    prop_sources: Vec<m::Expr>,
    /// Explicit properties after the last spread, in source-model object form.
    trailing_props: BTreeMap<String, m::Expr>,
    class_name: Option<(Ast<'tree>, m::Expr)>,
    style: Option<(Ast<'tree>, m::Expr)>,
    children: Option<m::Expr>,
    open_class: bool,
}

fn object_merge_expr(base: &m::Expr, overlay: &m::Expr) -> m::Expr {
    match (base, overlay) {
        (
            m::Expr::Object {
                properties: base_properties,
            },
            m::Expr::Object {
                properties: overlay_properties,
            },
        ) => {
            let mut properties = base_properties.clone();
            properties.extend(overlay_properties.clone());
            m::Expr::Object { properties }
        }
        _ => {
            let mut reads = Vec::new();
            push_direct_reads(base, &mut reads);
            push_direct_reads(overlay, &mut reads);
            m::Expr::Opaque {
                text: "useRender merged style".into(),
                reads,
            }
        }
    }
}

fn event_merge_expr(render: &m::Expr, internal: &m::Expr) -> m::Expr {
    let mut reads = Vec::new();
    push_direct_reads(render, &mut reads);
    push_direct_reads(internal, &mut reads);
    m::Expr::Opaque {
        text: "useRender merged event handler".into(),
        reads,
    }
}

fn joined_class_expr(render: Option<m::Expr>, internal: Option<m::Expr>) -> Option<m::Expr> {
    match (render, internal) {
        (Some(render), Some(internal)) => Some(m::Expr::Array {
            items: vec![render, internal],
        }),
        (Some(render), None) => Some(render),
        (None, Some(internal)) => Some(internal),
        (None, None) => None,
    }
}

fn static_class_text(expr: &m::Expr) -> Option<String> {
    match expr {
        m::Expr::Literal { value } => value.as_str().map(str::to_owned),
        m::Expr::Array { items } => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    m::Expr::Literal { value }
                        if value.is_null() || value.as_bool() == Some(false) => {}
                    m::Expr::Literal { value } => {
                        out.push(value.as_str()?.to_owned());
                    }
                    m::Expr::Undefined => {}
                    m::Expr::Array { .. } => out.push(static_class_text(item)?),
                    _ => return None,
                }
            }
            Some(out.join(" "))
        }
        _ => None,
    }
}

/// Flush the attributes before a spread as one ordered object source. JSX props apply
/// left-to-right, while the trailing `props` map is only the unordered tail after the last spread.
fn flush_ordered_props(props: &mut BTreeMap<String, m::Expr>, sources: &mut Vec<m::Expr>) {
    if !props.is_empty() {
        sources.push(m::Expr::Object {
            properties: std::mem::take(props),
        });
    }
}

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

fn reidentify_expr(expr: &mut m::Expr, old_prefix: &str, new_prefix: &str) {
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

fn reidentify_values(values: &mut BTreeMap<String, m::Expr>, old_prefix: &str, new_prefix: &str) {
    for value in values.values_mut() {
        reidentify_expr(value, old_prefix, new_prefix);
    }
}

pub(crate) fn push_direct_reads(expr: &m::Expr, reads: &mut Vec<m::Expr>) {
    let bound = std::collections::BTreeSet::new();
    push_direct_reads_in_scope(expr, &bound, reads);
}

fn push_binding_pattern_names(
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

fn expr_has_bounded_object(expr: &m::Expr) -> bool {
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

#[path = "render_callbacks.rs"]
mod callbacks;

/// Resolve a re-export chain to the registry module that supplies a class helper.
/// Only static `export { x } from "module"` re-exports are followed; local function
/// implementations are not treated as registry re-exports.
fn registry_export_target(
    files: &Files,
    module: &str,
    name: &str,
    depth: usize,
) -> Option<(String, String)> {
    if depth > 8 {
        return None;
    }
    if !files.contains_key(module) {
        return Some((module.to_owned(), name.to_owned()));
    }
    let file = files.get(module)?;
    for statement in children(file.tree.root_node()) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let Some(source) = field(statement, "source") else {
            continue;
        };
        let target = crate::symbols::export_text(file.text(source));
        let next = file.reexports.get(target).map_or(target, String::as_str);
        let Some(clause) = children(statement)
            .into_iter()
            .find(|n| n.kind() == "export_clause")
        else {
            continue;
        };
        for part in children(clause) {
            let Some(local) = file.name(part, "name") else {
                continue;
            };
            if file.name(part, "alias").unwrap_or(local) == name
                && let Some(target) = registry_export_target(files, next, local, depth + 1)
            {
                return Some(target);
            }
        }
    }
    None
}

fn registry_helper_kind(helper: &str) -> Option<m::RegistryClassHelper> {
    match helper {
        "clsx" => Some(m::RegistryClassHelper::Clsx),
        "cva" => Some(m::RegistryClassHelper::Cva),
        "tailwindMerge" => Some(m::RegistryClassHelper::TailwindMerge),
        "cn" => Some(m::RegistryClassHelper::Cn),
        _ => None,
    }
}

fn class_value_text(value: &serde_json::Value) -> Option<String> {
    let mut parts = Vec::new();
    fn append(value: &serde_json::Value, parts: &mut Vec<String>) -> Option<()> {
        match value {
            serde_json::Value::String(text) => parts.push(text.clone()),
            serde_json::Value::Number(number) => parts.push(number.to_string()),
            serde_json::Value::Array(items) => {
                for item in items {
                    append(item, parts)?;
                }
            }
            serde_json::Value::Object(entries) => {
                for (key, enabled) in entries {
                    if truthy_json(enabled) {
                        parts.push(key.clone());
                    }
                }
            }
            serde_json::Value::Null | serde_json::Value::Bool(_) => {}
        }
        Some(())
    }
    append(value, &mut parts)?;
    Some(join_classes(parts))
}

fn scalar_choice(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value.clone()),
        serde_json::Value::Bool(value) => Some(value.to_string()),
        serde_json::Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn registry_cva_config(
    files: &Files,
    file: &File,
    local: &str,
) -> Option<(m::RegistryClassConfig, String, String)> {
    if file.bindings.contains_key(local) {
        return None;
    }
    let factory = find_declarator(file, file.tree.root_node(), local)
        .and_then(|node| field(node, "value"))
        .map(unwrap_expr)
        .filter(|value| value.kind() == "call_expression")?;
    let callee = field(factory, "function").filter(|node| node.kind() == "identifier")?;
    let (module, export) = file.bindings.get(file.text(callee))?;
    let (module, export) = registry_export_target(files, module, export, 0)?;
    if module != "class-variance-authority" || export != "cva" {
        return None;
    }
    let arguments = field(factory, "arguments")?;
    let base = match first(arguments) {
        Some(value) => Some(class_value_text(&static_literal(file, value)?)?),
        None => None,
    };
    let config_node = children(arguments).get(1).copied();
    if config_node.is_some_and(|node| node.kind() != "object") {
        return None;
    }
    let mut variants = BTreeMap::new();
    let mut default_variants = BTreeMap::new();
    let mut compound_variants = Vec::new();
    if let Some(config_node) = config_node.filter(|node| node.kind() == "object") {
        if object_pair(file, config_node, "variants").is_some_and(|node| node.kind() != "object")
            || object_pair(file, config_node, "defaultVariants")
                .is_some_and(|node| node.kind() != "object")
            || object_pair(file, config_node, "compoundVariants")
                .is_some_and(|node| node.kind() != "array")
        {
            return None;
        }
        if let Some(node) =
            object_pair(file, config_node, "variants").filter(|v| v.kind() == "object")
        {
            for (group, choices_node) in pair_entries(file, node) {
                if choices_node.kind() != "object" {
                    return None;
                }
                let mut choices = BTreeMap::new();
                for (choice, value_node) in pair_entries(file, choices_node) {
                    let value = static_literal(file, value_node)?;
                    choices.insert(choice, class_value_text(&value)?);
                }
                variants.insert(group, choices);
            }
        }
        if let Some(node) =
            object_pair(file, config_node, "defaultVariants").filter(|v| v.kind() == "object")
        {
            for (group, value_node) in pair_entries(file, node) {
                let value = static_literal(file, value_node)?;
                default_variants.insert(group, scalar_choice(&value)?);
            }
        }
        if let Some(node) =
            object_pair(file, config_node, "compoundVariants").filter(|v| v.kind() == "array")
        {
            for entry in children(node) {
                if entry.kind() != "object" {
                    return None;
                }
                let mut when = BTreeMap::new();
                let mut classes = Vec::new();
                for (key, value_node) in pair_entries(file, entry) {
                    let value = static_literal(file, value_node)?;
                    if key == "class" || key == "className" {
                        classes.push(class_value_text(&value)?);
                        continue;
                    }
                    let values = match &value {
                        serde_json::Value::Array(items) => items
                            .iter()
                            .map(scalar_choice)
                            .collect::<Option<Vec<_>>>()?,
                        _ => vec![scalar_choice(&value)?],
                    };
                    when.insert(key, values);
                }
                compound_variants.push(m::RegistryCvaCompoundVariant {
                    variants: when,
                    classes,
                });
            }
        }
    }
    Some((
        m::RegistryClassConfig::Cva {
            base,
            variants,
            default_variants,
            compound_variants,
        },
        module,
        export,
    ))
}

fn opaque_local_parameters(
    file: &File,
    node: Ast<'_>,
    out: &mut std::collections::BTreeSet<String>,
) {
    if matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) && let Some(parameters) = field(node, "parameters").or_else(|| field(node, "parameter"))
    {
        let nodes = if parameters.kind() == "formal_parameters" {
            children(parameters)
        } else {
            vec![parameters]
        };
        for parameter in nodes {
            if let Some((name, _, _)) = parameter_binding(file, parameter) {
                out.insert(name);
            }
        }
    }
    for child in children(node) {
        opaque_local_parameters(file, child, out);
    }
}

impl Context<'_> {
    fn component(&self, name: &str) -> Option<String> {
        if let Some((file, export)) = symbol(self.files, self.file, name) {
            let id = format!("{}#{export}", file.path);
            if self.signatures.contains_key(&id) {
                return Some(id);
            }
        }
        let dynamic = super::query_views::dynamic_bindings(self.file);
        let (module, export) = dynamic.get(name)?;
        let file = self.files.get(module)?;
        let id = format!("{}#{export}", file.path);
        self.signatures.contains_key(&id).then_some(id)
    }
    fn class_input(&self, node: Ast<'_>) -> m::Expr {
        let node = unwrap_expr(node);
        self.class_call(node, None, 0)
            .unwrap_or_else(|| self.expr(node))
    }

    fn class_input_substituted(
        &self,
        node: Ast<'_>,
        substitutions: &BTreeMap<String, m::Expr>,
        depth: usize,
    ) -> m::Expr {
        let node = unwrap_expr(node);
        if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
            && let Some(expr) = substitutions.get(self.file.text(node))
        {
            return expr.clone();
        }
        self.class_call(node, Some(substitutions), depth)
            .unwrap_or_else(|| self.expr_substituted(node, substitutions, depth))
    }

    fn substituted_reads(
        &self,
        node: Ast<'_>,
        substitutions: &BTreeMap<String, m::Expr>,
    ) -> Vec<m::Expr> {
        fn uses_name(file: &File, node: Ast<'_>, name: &str) -> bool {
            if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
                && file.text(node) == name
            {
                return true;
            }
            children(node)
                .into_iter()
                .any(|child| uses_name(file, child, name))
        }
        let mut reads = Vec::new();
        for (_, expr) in substitutions
            .iter()
            .filter(|(name, _)| uses_name(self.file, node, name))
        {
            push_direct_reads(expr, &mut reads);
        }
        reads
    }

    /// Lower a bounded expression inside a single-return project function after replacing
    /// its simple parameters with the caller's already modeled expressions. Unsupported
    /// syntax stays opaque, but retains the substituted inputs it reads.
    fn expr_substituted(
        &self,
        node: Ast<'_>,
        substitutions: &BTreeMap<String, m::Expr>,
        depth: usize,
    ) -> m::Expr {
        let node = unwrap_expr(node);
        if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
            && let Some(expr) = substitutions.get(self.file.text(node))
        {
            return expr.clone();
        }
        if depth >= 8 {
            return m::Expr::Opaque {
                text: self.file.text(node).into(),
                reads: self.substituted_reads(node, substitutions),
            };
        }
        if self.substituted_reads(node, substitutions).is_empty() {
            return self.expr(node);
        }
        let opaque = |context: &Self| m::Expr::Opaque {
            text: context.file.text(node).into(),
            reads: context.substituted_reads(node, substitutions),
        };
        match node.kind() {
            "ternary_expression" => m::Expr::Conditional {
                condition: Box::new(self.expr_substituted(
                    field(node, "condition").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                consequent: Box::new(self.expr_substituted(
                    field(node, "consequence").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                alternate: Box::new(self.expr_substituted(
                    field(node, "alternative").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "binary_expression" => m::Expr::Binary {
                operator: self.file.name(node, "operator").unwrap_or("?").into(),
                left: Box::new(self.expr_substituted(
                    field(node, "left").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                right: Box::new(self.expr_substituted(
                    field(node, "right").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "unary_expression" => m::Expr::Unary {
                operator: self.file.name(node, "operator").unwrap_or("?").into(),
                value: Box::new(self.expr_substituted(
                    field(node, "argument").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "subscript_expression" => m::Expr::Index {
                object: Box::new(self.expr_substituted(
                    field(node, "object").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                key: Box::new(self.expr_substituted(
                    field(node, "index").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "member_expression" => {
                let object = self.expr_substituted(
                    field(node, "object").unwrap_or(node),
                    substitutions,
                    depth + 1,
                );
                self.file
                    .name(node, "property")
                    .map(|property| Self::append_static_key(object, property.into()))
                    .unwrap_or_else(|| opaque(self))
            }
            "array" => m::Expr::Array {
                items: children(node)
                    .into_iter()
                    .map(|child| self.expr_substituted(child, substitutions, depth + 1))
                    .collect(),
            },
            "object" => {
                let mut properties = BTreeMap::new();
                let mut supported = true;
                for child in children(node) {
                    if child.kind() == "pair" {
                        let Some(key) =
                            field(child, "key").and_then(|key| object_key(self.file, key))
                        else {
                            supported = false;
                            break;
                        };
                        let Some(value) = field(child, "value") else {
                            supported = false;
                            break;
                        };
                        properties
                            .insert(key, self.expr_substituted(value, substitutions, depth + 1));
                    } else if child.kind() == "shorthand_property_identifier" {
                        let key = self.file.text(child).to_owned();
                        let value = self.expr_substituted(child, substitutions, depth + 1);
                        properties.insert(key, value);
                    } else {
                        supported = false;
                        break;
                    }
                }
                if supported {
                    m::Expr::Object { properties }
                } else {
                    opaque(self)
                }
            }
            "template_string" => {
                let parts = children(node);
                if parts.len() <= 32
                    && parts.iter().all(|part| {
                        matches!(part.kind(), "string_fragment" | "template_substitution")
                    })
                {
                    let mut text = m::Expr::Literal { value: "".into() };
                    for part in parts {
                        let piece = if part.kind() == "string_fragment" {
                            m::Expr::Literal {
                                value: self.file.text(part).into(),
                            }
                        } else if let Some(value) = first(part) {
                            self.expr_substituted(value, substitutions, depth + 1)
                        } else {
                            continue;
                        };
                        text = m::Expr::Binary {
                            operator: "+".into(),
                            left: Box::new(text),
                            right: Box::new(piece),
                        };
                    }
                    text
                } else {
                    opaque(self)
                }
            }
            _ => opaque(self),
        }
    }

    fn project_switch_call(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 5 || node.kind() != "call_expression" {
            return None;
        }
        let function = field(node, "function")?;
        if function.kind() != "identifier"
            || self.file.bindings.contains_key(self.file.text(function))
        {
            return None;
        }
        let parts = project_switch_function_parts(self.file, self.file.text(function))?;
        if parts.parameters.iter().any(|(_, rest, _)| *rest) {
            return None;
        }
        let supplied = children(field(node, "arguments")?);
        if supplied.len() > parts.parameters.len()
            || parts
                .parameters
                .iter()
                .skip(supplied.len())
                .any(|(_, _, optional)| !optional)
        {
            return None;
        }
        let mut substitutions = BTreeMap::new();
        for (index, (name, _, _)) in parts.parameters.iter().enumerate() {
            let value = supplied
                .get(index)
                .map_or(m::Expr::Undefined, |argument| self.expr(*argument));
            substitutions.insert(name.clone(), value);
        }
        let discriminant = self.expr_substituted(parts.discriminant, &substitutions, depth + 1);
        let mut out = parts.default.map_or(m::Expr::Undefined, |default| {
            self.expr_substituted(default, &substitutions, depth + 1)
        });
        for (case, returned) in parts.cases.iter().rev() {
            out = m::Expr::Conditional {
                condition: Box::new(m::Expr::Binary {
                    operator: "===".into(),
                    left: Box::new(discriminant.clone()),
                    right: Box::new(m::Expr::Literal {
                        value: case.clone(),
                    }),
                }),
                consequent: Box::new(self.expr_substituted(*returned, &substitutions, depth + 1)),
                alternate: Box::new(out),
            };
        }
        Some(out)
    }

    fn argument_class_expr(
        &self,
        node: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> m::Expr {
        if let Some(substitutions) = substitutions {
            self.class_input_substituted(node, substitutions, depth)
        } else {
            self.class_input(node)
        }
    }

    /// Substitute a same-file, single-expression function called in class position.
    /// The body must be expression-pure by construction: no statements, assignments,
    /// loops, or nested control flow can occur inside the single returned expression.
    fn project_function_class_call(
        &self,
        local: &str,
        arguments: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= 5 || self.file.bindings.contains_key(local) {
            return None;
        }
        let (parameters, body) = project_function_parts(self.file, local)?;
        if parameters.iter().any(|(_, rest, _)| *rest) {
            return None;
        }
        let supplied = children(arguments);
        if supplied.len() > parameters.len()
            || parameters
                .iter()
                .skip(supplied.len())
                .any(|(_, _, optional)| !optional)
        {
            return None;
        }
        let mut substituted = BTreeMap::new();
        for (index, (name, _, _)) in parameters.iter().enumerate() {
            let value = supplied.get(index).map_or(m::Expr::Undefined, |node| {
                self.argument_class_expr(*node, substitutions, depth + 1)
            });
            substituted.insert(name.clone(), value);
        }
        Some(self.class_input_substituted(body, &substituted, depth + 1))
    }

    fn class_call(
        &self,
        node: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= 6 || node.kind() != "call_expression" {
            return None;
        }
        let function = field(node, "function")?;
        if function.kind() != "identifier" {
            return None;
        }
        let args = field(node, "arguments")?;
        let local = self.file.text(function);
        if let Some((module, export)) = self.file.bindings.get(local)
            && let Some((module, export)) = registry_export_target(self.files, module, export, 0)
            && let Some(registry) = self.registry
            && let Some((rule, package)) =
                registry.class_helper_rule(&self.file.path, &module, &export)
            && let Some(helper) = registry_helper_kind(&rule.helper)
            && !matches!(helper, m::RegistryClassHelper::Cva)
        {
            return Some(m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: rule.id.clone(),
                    package,
                    helper,
                    arguments: children(args)
                        .into_iter()
                        .map(|n| self.argument_class_expr(n, substitutions, depth))
                        .collect(),
                    config: None,
                }),
            });
        }
        if !self.file.bindings.contains_key(local)
            && let Some((config, module, export)) =
                registry_cva_config(self.files, self.file, local)
            && let Some(registry) = self.registry
            && let Some((rule, package)) =
                registry.class_helper_rule(&self.file.path, &module, &export)
        {
            return Some(m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: rule.id.clone(),
                    package,
                    helper: m::RegistryClassHelper::Cva,
                    arguments: children(args)
                        .into_iter()
                        .map(|n| self.argument_class_expr(n, substitutions, depth))
                        .collect(),
                    config: Some(config),
                }),
            });
        }
        if let Some(registry) = self.registry
            && let Some(project) = project_class_helper(self.files, registry, self.file, local)
        {
            let arguments = children(args)
                .into_iter()
                .map(|n| self.argument_class_expr(n, substitutions, depth))
                .collect::<Vec<_>>();
            let clsx = m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: project.clsx_rule,
                    package: project.clsx_package,
                    helper: m::RegistryClassHelper::Clsx,
                    arguments,
                    config: None,
                }),
            };
            return Some(if let Some(merge) = project.merge {
                m::Expr::RegistryClass {
                    registry_class: Box::new(m::RegistryClass {
                        rule: merge.rule,
                        package: merge.package,
                        helper: m::RegistryClassHelper::TailwindMerge,
                        arguments: vec![clsx],
                        config: merge
                            .theme
                            .map(|theme| m::RegistryClassConfig::TailwindMerge { theme }),
                    }),
                }
            } else {
                clsx
            });
        }
        if let Some(expr) = self.project_function_class_call(local, args, substitutions, depth) {
            return Some(expr);
        }
        None
    }

    fn type_object<'a>(
        files: &'a Files,
        file: &'a File,
        node: Ast<'a>,
        depth: usize,
    ) -> Option<(&'a File, Ast<'a>)> {
        if depth >= 12 {
            return None;
        }
        let node = unwrap_expr(node);
        if node.kind() == "object_type" {
            return Some((file, node));
        }
        if matches!(node.kind(), "intersection_type" | "parenthesized_type") {
            return children(node)
                .into_iter()
                .find_map(|part| Self::type_object(files, file, part, depth + 1));
        }
        if node.kind() == "type_identifier" {
            let (target, name) = symbol(files, file, file.text(node))?;
            for declaration in target.declarations() {
                if target.name(declaration, "name") != Some(name) {
                    continue;
                }
                if declaration.kind() == "interface_declaration"
                    && let Some(body) = field(declaration, "body")
                {
                    return Some((target, body));
                }
                if declaration.kind() == "type_alias_declaration"
                    && let Some(value) = field(declaration, "value")
                    && unwrap_expr(value).kind() == "object_type"
                {
                    return Some((target, unwrap_expr(value)));
                }
            }
        }
        None
    }

    fn schema_object<'a>(files: &'a Files, schema: &str) -> Option<(&'a File, Ast<'a>)> {
        let (path, name) = schema.split_once('#')?;
        let file = files.get(path)?;
        for declaration in file.declarations() {
            if file.name(declaration, "name") != Some(name) {
                continue;
            }
            if declaration.kind() == "interface_declaration"
                && let Some(body) = field(declaration, "body")
            {
                return Some((file, body));
            }
            if declaration.kind() == "type_alias_declaration"
                && let Some(value) = field(declaration, "value")
                && unwrap_expr(value).kind() == "object_type"
            {
                return Some((file, unwrap_expr(value)));
            }
        }
        None
    }

    /// Statically declared keys of an object-typed member chain. This is syntax evidence only:
    /// it never evaluates the object and it is used solely to flatten a spread into the keys
    /// the declared type proves may be present.
    fn typed_spread_fields(&self, usage: Ast<'_>) -> Option<Vec<(String, m::Expr)>> {
        let base = self.expr(usage);
        let (schema, mut path) = match &base {
            m::Expr::Item { list, path } => {
                let schema = match self.item_types.get(list)? {
                    m::TypeRef::Object { schema } => schema.clone(),
                    _ => return None,
                };
                (schema, path.clone())
            }
            m::Expr::Slot { slot, path } => {
                let schema = match self
                    .slots
                    .iter()
                    .find(|candidate| &candidate.id == slot)?
                    .ty
                {
                    m::TypeRef::Object { ref schema } => schema.clone(),
                    _ => return None,
                };
                (schema, path.clone())
            }
            _ => return None,
        };
        if path.is_empty() {
            return None;
        }
        let (mut type_file, mut object) = Self::schema_object(self.files, &schema)?;
        let final_type = loop {
            let segment = path.remove(0);
            let property = children(object).into_iter().find(|child| {
                child.kind() == "property_signature"
                    && type_file.name(*child, "name") == Some(segment.as_str())
            })?;
            let ty = field(property, "type").map(unwrap_expr)?;
            if path.is_empty() {
                break ty;
            }
            let resolved = Self::type_object(self.files, type_file, ty, 0)?;
            type_file = resolved.0;
            object = resolved.1;
        };
        let (_, record) = Self::type_object(self.files, type_file, final_type, 0)?;
        let keys = children(record)
            .into_iter()
            .filter(|child| child.kind() == "property_signature")
            .filter_map(|child| type_file.name(child, "name").map(str::to_owned))
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return None;
        }
        Some(
            keys.into_iter()
                .map(|key| (key.clone(), Self::append_static_key(base.clone(), key)))
                .collect(),
        )
    }

    fn append_static_key(expr: m::Expr, key: String) -> m::Expr {
        match expr {
            m::Expr::Slot { slot, mut path } => {
                path.push(key);
                m::Expr::Slot { slot, path }
            }
            m::Expr::Item { list, mut path } => {
                path.push(key);
                m::Expr::Item { list, path }
            }
            m::Expr::Binding { name, mut path } => {
                path.push(key);
                m::Expr::Binding { name, path }
            }
            object => m::Expr::Index {
                object: Box::new(object),
                key: Box::new(m::Expr::Literal { value: key.into() }),
            },
        }
    }

    fn binding(&self, n: Ast<'_>) -> Option<m::Expr> {
        self.binding_at(n, 0)
    }

    /// An initializer may be inlined only when every free slot, item, or render-function
    /// binding in the lowered expression is still in scope at the use site. Callback-local
    /// parameters are not free reads; `push_direct_reads` keeps them inside their function.
    fn inlined_reads_in_scope(&self, expr: &m::Expr) -> bool {
        let mut reads = Vec::new();
        push_direct_reads(expr, &mut reads);
        reads.iter().all(|read| {
            if matches!(read, m::Expr::Slot { .. }) {
                return true;
            }
            if let m::Expr::Item { list, .. } = read {
                return self.items.iter().any(|(_, item_list, _)| item_list == list);
            }
            if let m::Expr::Binding { name, .. } = read {
                return self.bindings.iter().rev().any(|scope| scope.contains(name));
            }
            false
        })
    }

    /// Resolve a constant object destructuring visible at an identifier, such as
    /// `const { error } = bag`. The outer `Option` records whether the identifier is
    /// locally bound; the inner one is `None` when that binding is not source-proven.
    /// This distinction prevents an unresolved local from falling through to an outer prop.
    fn destructured_local_read(&self, usage: Ast<'_>, name: &str) -> Option<Option<m::Expr>> {
        let mut blocks = Vec::new();
        let mut cursor = usage;
        while let Some(parent) = cursor.parent() {
            if parent.kind() == "statement_block" {
                blocks.push(parent);
            }
            if matches!(
                parent.kind(),
                "arrow_function"
                    | "function_expression"
                    | "function_declaration"
                    | "generator_function"
                    | "generator_function_declaration"
                    | "method_definition"
            ) {
                let parameters = field(parent, "parameters").or_else(|| field(parent, "parameter"));
                if parameters.is_some_and(|params| pattern_binds_name(self.file, params, name)) {
                    break;
                }
            }
            cursor = parent;
        }
        for block in blocks {
            for statement in children(block) {
                if !matches!(
                    statement.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) {
                    continue;
                }
                for declarator in children(statement) {
                    if declarator.kind() != "variable_declarator" {
                        continue;
                    }
                    let Some(pattern) = field(declarator, "name") else {
                        continue;
                    };
                    if !pattern_binds_name(self.file, pattern, name) {
                        continue;
                    }
                    let slot_origin = |node: Ast<'_>| {
                        self.slots.iter().any(|slot| {
                            slot.name == name
                                && slot.location.file == self.file.path
                                && slot.location.start as usize == node.start_byte()
                        })
                    };
                    // Plain declarations can shadow a runtime input. Array destructuring is
                    // the hook slot's own binding shape (`const [narrow] = useState(...)`),
                    // so it is not a destructive object-property read and must fall through
                    // to ordinary slot resolution.
                    if pattern.kind() == "identifier" {
                        // A prior immutable local shadows a prop or external input of the same
                        // name. When its initializer is inside the structured or bounded-pure
                        // subset, inline that exact value instead of falling back to the
                        // shadowed slot. Mutable or unsupported bindings stay opaque, except
                        // hook-owned slots which keep their ordinary slot meaning.
                        if statement
                            .child(0)
                            .is_some_and(|token| token.kind() == "const")
                            && statement.end_byte() <= usage.start_byte()
                            && !crate::local_is_mutated(self.file, block, name)
                            && let Some(value) = field(declarator, "value").map(unwrap_expr)
                            && !mentions_identifier(self.file, value, name)
                            && let Some(expr) = self
                                .structured_operand_at(value, 0)
                                .or_else(|| {
                                    let locals = self.const_local_expressions(
                                        block,
                                        declarator.start_byte(),
                                        0,
                                    );
                                    self.pure_expression_with_locals(value, &locals)
                                })
                                .filter(|expr| self.inlined_reads_in_scope(expr))
                        {
                            return Some(Some(expr));
                        }
                        if slot_origin(pattern) {
                            continue;
                        }
                        return Some(None);
                    }
                    if pattern.kind() != "object_pattern" {
                        continue;
                    }
                    if !statement
                        .child(0)
                        .is_some_and(|token| token.kind() == "const")
                        || statement.end_byte() > usage.start_byte()
                    {
                        return Some(None);
                    }
                    let mut key = None;
                    let mut binding_node = None;
                    let mut unsupported = false;
                    for binding in children(pattern) {
                        match binding.kind() {
                            "shorthand_property_identifier_pattern"
                                if self.file.text(binding) == name =>
                            {
                                key = Some(name.to_owned());
                                binding_node = Some(binding);
                            }
                            "pair_pattern" => {
                                let value = field(binding, "value").unwrap_or(binding);
                                if matches!(
                                    value.kind(),
                                    "identifier" | "shorthand_property_identifier_pattern"
                                ) && self.file.text(value) == name
                                {
                                    key = field(binding, "key")
                                        .and_then(|key| object_key(self.file, key));
                                    binding_node = Some(value);
                                }
                            }
                            "object_assignment_pattern" | "assignment_pattern"
                                if pattern_binds_name(self.file, binding, name) =>
                            {
                                unsupported = true;
                            }
                            _ if pattern_binds_name(self.file, binding, name) => {
                                unsupported = true;
                            }
                            _ => {}
                        }
                    }
                    if let Some(binding_node) = binding_node
                        && let Some(slot) = self.slots.iter().find(|slot| {
                            slot.name == name
                                && slot.location.file == self.file.path
                                && slot.location.start as usize == binding_node.start_byte()
                        })
                        && !matches!(slot.initial, Some(m::Expr::Slot { .. }))
                    {
                        continue;
                    }
                    if unsupported {
                        return Some(None);
                    }
                    let Some(key) = key else {
                        return Some(None);
                    };
                    let Some(value) = field(declarator, "value") else {
                        return Some(None);
                    };
                    let base = self.binding(value).or_else(|| {
                        self.structured_operand_at(unwrap_expr(value), 0)
                            .or_else(|| self.pure_expression(unwrap_expr(value)))
                            .filter(|expr| self.inlined_reads_in_scope(expr))
                    });
                    return Some(base.map(|base| Self::append_static_key(base, key)));
                }
            }
        }
        None
    }

    /// Lower a bounded member/subscript chain. Static properties remain field paths on direct
    /// reads; computed keys become explicit indexed expressions. Unsupported or deeply nested
    /// chains return `None` so the caller records opaque source instead of guessing a value.
    fn binding_at(&self, mut n: Ast<'_>, depth: usize) -> Option<m::Expr> {
        const EXPRESSION_DEPTH_LIMIT: usize = 24;
        if depth >= EXPRESSION_DEPTH_LIMIT {
            return None;
        }
        enum Segment<'a> {
            Static(String, bool),
            Key(Ast<'a>, bool),
        }
        let mut segments = Vec::new();
        while matches!(n.kind(), "member_expression" | "subscript_expression") {
            if segments.len() >= EXPRESSION_DEPTH_LIMIT {
                return None;
            }
            let optional = field(n, "optional_chain").is_some();
            if n.kind() == "member_expression" {
                segments.push(Segment::Static(
                    self.file.name(n, "property")?.into(),
                    optional,
                ));
            } else {
                let index = field(n, "index")?;
                let static_key = literal(self.file, index).and_then(|value| match value {
                    serde_json::Value::String(value) => Some(value),
                    serde_json::Value::Number(value) => Some(value.to_string()),
                    _ => None,
                });
                if let Some(key) = static_key.filter(|key| !key.is_empty()) {
                    segments.push(Segment::Static(key, optional));
                } else {
                    segments.push(Segment::Key(index, optional));
                }
            }
            n = field(n, "object")?;
        }
        segments.reverse();
        let mut expr = if self.class_render && n.kind() == "this" {
            if matches!(segments.first(), Some(Segment::Static(name, _)) if name == "state") {
                let slot = self
                    .slots
                    .iter()
                    .find(|slot| slot.name == "state" && slot.kind == m::SlotKind::Local)?;
                let Some(m::Expr::Literal { value }) = slot.initial.as_ref() else {
                    return None;
                };
                if matches!(segments.first(), Some(Segment::Static(_, true))) {
                    return None;
                }
                let mut keys = Vec::new();
                for segment in segments.iter().skip(1) {
                    match segment {
                        Segment::Static(key, false) => keys.push(key.as_str()),
                        _ => return None,
                    }
                }
                let path = crate::class_initial_state::field_path(value, &keys)?;
                let slot_id = slot.id.clone();
                segments.clear();
                m::Expr::Slot {
                    slot: slot_id,
                    path,
                }
            } else {
                if !matches!(segments.first(), Some(Segment::Static(props, _)) if props == "props")
                {
                    return None;
                }
                let Some(Segment::Static(name, _)) = segments.get(1) else {
                    return None;
                };
                let slot = self.slots.iter().find(|s| &s.name == name)?;
                segments.drain(..2);
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            }
        } else if matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
            let name = self.file.text(n);
            if Some(name) == self.props_object {
                let Some(Segment::Static(first, _)) = segments.first() else {
                    return None;
                };
                let slot = self.slots.iter().find(|s| &s.name == first)?;
                segments.drain(..1);
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            } else if self.bindings.iter().rev().any(|scope| scope.contains(name)) {
                m::Expr::Binding {
                    name: name.into(),
                    path: vec![],
                }
            } else if let Some((_, list, path)) =
                self.items.iter().rev().find(|(item, ..)| item == name)
            {
                m::Expr::Item {
                    list: list.clone(),
                    path: path.clone(),
                }
            } else if self.class_render {
                return None;
            } else if let Some(destructured) = self.destructured_local_read(n, name) {
                destructured?
            } else {
                let slot = if let Some(slot) = self.slots.iter().find(|s| s.name == name) {
                    slot
                } else {
                    let rest = self.slots.iter().find(|s| {
                        s.kind == m::SlotKind::Prop && s.name.strip_prefix("...") == Some(name)
                    })?;
                    match segments.first() {
                        None => rest,
                        Some(Segment::Static(key, _)) if key == "children" => {
                            if let Some(child) = self
                                .slots
                                .iter()
                                .find(|s| s.name == "children" && s.location == rest.location)
                            {
                                segments.remove(0);
                                child
                            } else {
                                rest
                            }
                        }
                        Some(_) => rest,
                    }
                };
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            }
        } else {
            return None;
        };
        for segment in segments {
            match segment {
                Segment::Static(key, true) => {
                    expr = m::Expr::OptionalIndex {
                        object: Box::new(expr),
                        key: Box::new(m::Expr::Literal { value: key.into() }),
                    }
                }
                Segment::Static(key, false) => expr = Self::append_static_key(expr, key),
                Segment::Key(key_node, optional) => {
                    let key = self.structured_operand_at(key_node, depth + 1)?;
                    expr = if optional {
                        m::Expr::OptionalIndex {
                            object: Box::new(expr),
                            key: Box::new(key),
                        }
                    } else {
                        m::Expr::Index {
                            object: Box::new(expr),
                            key: Box::new(key),
                        }
                    };
                }
            }
        }
        Some(expr)
    }
    /// Evaluate only syntax-proven immutable bindings and closed boolean/string/class-helper
    /// expressions. Anything outside this bounded subset remains opaque rather than executed.
    fn static_value(&self, node: Ast<'_>) -> Option<serde_json::Value> {
        let n = unwrap_expr(node);
        if let Some(value) = eval_static(self.files, self.file, n, 0) {
            return Some(value);
        }
        if let Some(value) = static_literal(self.file, n) {
            return Some(value);
        }
        if n.kind() == "identifier" || n.kind() == "member_expression" {
            let mut base = n;
            let mut path = Vec::new();
            while base.kind() == "member_expression" {
                path.push(self.file.name(base, "property")?.to_owned());
                base = field(base, "object")?;
            }
            if base.kind() == "identifier" {
                path.reverse();
                return self
                    .constants
                    .get(self.file.text(base))
                    .and_then(|value| static_path(value, &path));
            }
        }
        match n.kind() {
            "ternary_expression" => {
                let condition = self.static_value(field(n, "condition")?)?;
                if truthy_json(&condition) {
                    self.static_value(field(n, "consequence")?)
                } else {
                    self.static_value(field(n, "alternative")?)
                }
            }
            "binary_expression" => {
                let left = self.static_value(field(n, "left")?)?;
                let operator = self.file.name(n, "operator")?;
                match operator {
                    "+" => plus_json(left, self.static_value(field(n, "right")?)?),
                    "&&" => {
                        if truthy_json(&left) {
                            self.static_value(field(n, "right")?)
                        } else {
                            Some(left)
                        }
                    }
                    "||" => {
                        if truthy_json(&left) {
                            Some(left)
                        } else {
                            self.static_value(field(n, "right")?)
                        }
                    }
                    "===" => Some((self.static_value(field(n, "right")?) == Some(left)).into()),
                    "!==" => Some((self.static_value(field(n, "right")?) != Some(left)).into()),
                    _ => None,
                }
            }
            "unary_expression" if self.file.name(n, "operator") == Some("!") => {
                Some((!truthy_json(&self.static_value(field(n, "argument")?)?)).into())
            }
            "call_expression" => crate::catalog::lookup(self.files, self.file, n),
            _ => None,
        }
    }
    fn structured_operand_at(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 24 {
            return None;
        }
        let n = unwrap_expr(node);
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return Some(expr);
        }
        if let Some(value) = literal(self.file, n) {
            return Some(m::Expr::Literal { value });
        }
        if let Some(catalog) = self.message_catalog
            && let Some(expr) = crate::message_namespace::resolve_message_parent(
                catalog, self.files, self.file, n, self.slots,
            )
        {
            return Some(expr);
        }
        if let Some(read) = self.table_chain(n) {
            return Some(read);
        }
        if let Some(read) = self.binding_at(n, depth) {
            return Some(read);
        }
        if let Some(expr) = self.project_switch_call(n, depth) {
            return Some(expr);
        }
        if let Some(value) = self.static_value(n) {
            return Some(m::Expr::Literal { value });
        }
        // Tree-sitter records the `undefined` keyword as its own node. A slot or
        // lexical binding named `undefined` has already won above; otherwise the
        // identifier is the language's known undefined value.
        if n.kind() == "undefined" || (n.kind() == "identifier" && self.file.text(n) == "undefined")
        {
            return Some(m::Expr::Undefined);
        }
        self.structured_expr_at(n, depth)
    }
    fn structured_expr(&self, node: Ast<'_>) -> Option<m::Expr> {
        self.structured_expr_at(node, 0)
    }
    fn structured_expr_at(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 24 {
            return None;
        }
        let n = unwrap_expr(node);
        if n.kind() == "ternary_expression" {
            let arm = |node| {
                self.structured_operand_at(node, depth + 1)
                    .or_else(|| (self.file.text(node) == "undefined").then_some(m::Expr::Undefined))
            };
            return Some(m::Expr::Conditional {
                condition: Box::new(self.structured_operand_at(field(n, "condition")?, depth + 1)?),
                consequent: Box::new(arm(field(n, "consequence")?)?),
                alternate: Box::new(arm(field(n, "alternative")?)?),
            });
        }
        if n.kind() == "template_string" {
            let parts = children(n);
            if parts.len() > 32
                || !parts
                    .iter()
                    .all(|p| matches!(p.kind(), "string_fragment" | "template_substitution"))
            {
                return None;
            }
            let mut text = m::Expr::Literal { value: "".into() };
            for part in parts {
                let piece = if part.kind() == "string_fragment" {
                    m::Expr::Literal {
                        value: self.file.text(part).into(),
                    }
                } else if let Some(value) = first(part) {
                    self.structured_operand_at(value, depth + 1)?
                } else {
                    continue;
                };
                text = m::Expr::Binary {
                    operator: "+".into(),
                    left: Box::new(text),
                    right: Box::new(piece),
                };
            }
            return Some(text);
        }
        if n.kind() == "object" {
            let mut properties = BTreeMap::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(self.file, key))?;
                        let value =
                            self.structured_operand_at(field(child, "value")?, depth + 1)?;
                        properties.insert(key, value);
                    }
                    "shorthand_property_identifier" => {
                        let key = self.file.text(child).to_owned();
                        let value = self.binding_at(child, depth + 1)?;
                        properties.insert(key, value);
                    }
                    _ => return None,
                }
            }
            return Some(m::Expr::Object { properties });
        }
        if n.kind() == "unary_expression" && self.file.name(n, "operator") == Some("!") {
            return Some(m::Expr::Unary {
                operator: "!".into(),
                value: Box::new(self.structured_operand_at(field(n, "argument")?, depth + 1)?),
            });
        }
        if n.kind() == "binary_expression" {
            let operator = self.file.name(n, "operator")?;
            if matches!(
                operator,
                "+" | "&&"
                    | "||"
                    | "??"
                    | "in"
                    | "==="
                    | "!=="
                    | "=="
                    | "!="
                    | ">"
                    | ">="
                    | "<"
                    | "<="
            ) {
                return Some(m::Expr::Binary {
                    operator: operator.into(),
                    left: Box::new(self.structured_operand_at(field(n, "left")?, depth + 1)?),
                    right: Box::new(self.structured_operand_at(field(n, "right")?, depth + 1)?),
                });
            }
        }
        None
    }
    fn is_react_context(&self, name: &str) -> bool {
        if !name.starts_with(char::is_uppercase) || self.named_read(name).is_some() {
            return false;
        }
        let Some((file, name)) = symbol(self.files, self.file, name) else {
            return false;
        };
        let Some(declarator) = Self::unique_declarator(file, name) else {
            return false;
        };
        let Some(scope) = declarator
            .parent()
            .and_then(|declaration| declaration.parent())
        else {
            return false;
        };
        if !matches!(scope.kind(), "program" | "export_statement") {
            return false;
        }
        let Some(value) = field(declarator, "value").map(unwrap_expr) else {
            return false;
        };
        if value.kind() != "call_expression" {
            return false;
        }
        let Some(function) = field(value, "function") else {
            return false;
        };
        if function.kind() == "member_expression" {
            if file.name(function, "property") != Some("createContext") {
                return false;
            }
            return field(function, "object").is_some_and(|object| {
                file.bindings
                    .get(file.text(object))
                    .is_some_and(|(module, export)| {
                        module == "react" && matches!(export.as_str(), "*" | "default")
                    })
            });
        }
        function.kind() == "identifier"
            && file
                .bindings
                .get(file.text(function))
                .is_some_and(|(module, export)| module == "react" && export == "createContext")
    }

    fn flex_render(&self, node: Ast<'_>, id: &str) -> Option<m::Node> {
        let file = self.file;
        let function = field(node, "function")?;
        let (module, export) = file.bindings.get(file.text(function))?;
        if module != "@tanstack/react-table" || export != "flexRender" {
            return None;
        }
        let arguments = children(field(node, "arguments")?);
        let [template, context] = arguments.as_slice() else {
            return None;
        };
        let kind = file.name(*template, "property")?;
        let target = match kind {
            "header" => "headerNode",
            "cell" => "cellNode",
            _ => return None,
        };
        let definition = field(*template, "object")?;
        let column = field(definition, "object")?;
        let item = field(column, "object")?;
        let getter = field(*context, "function")?;
        if item.kind() != "identifier"
            || file.name(definition, "property") != Some("columnDef")
            || file.name(column, "property") != Some("column")
            || file.name(getter, "property") != Some("getContext")
            || file.name(getter, "object") != Some(file.text(item))
            || !children(field(*context, "arguments")?).is_empty()
        {
            return None;
        }
        let value = self.named_read(file.text(item))?;
        let mut properties = BTreeMap::from([(kind.into(), value.clone())]);
        if kind == "cell" {
            properties.insert(
                "row".into(),
                Self::append_static_key(value.clone(), "row".into()),
            );
        }
        properties.insert(
            "column".into(),
            Self::append_static_key(value.clone(), "column".into()),
        );
        Some(m::Node::Invoke(m::Invoke {
            id: id.into(),
            callee: Self::append_static_key(value, target.into()),
            arguments: vec![m::Expr::Object { properties }],
            location: file.loc(node),
        }))
    }

    fn named_read(&self, name: &str) -> Option<m::Expr> {
        if self.bindings.iter().rev().any(|scope| scope.contains(name)) {
            Some(m::Expr::Binding {
                name: name.into(),
                path: vec![],
            })
        } else if let Some((_, list, path)) =
            self.items.iter().rev().find(|(item, ..)| item == name)
        {
            Some(m::Expr::Item {
                list: list.clone(),
                path: path.clone(),
            })
        } else {
            let slot = self.slots.iter().find(|slot| slot.name == name)?;
            Some(m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            })
        }
    }
    /// Resolve a template literal built from constant destructuring of a callback argument.
    fn local_template_parts(&self, usage: Ast<'_>) -> Option<Vec<m::Expr>> {
        if usage.kind() != "identifier" {
            return None;
        }
        let mut scope = usage.parent()?;
        while scope.kind() != "statement_block" {
            if matches!(scope.kind(), "arrow_function" | "function_expression") {
                return None;
            }
            scope = scope.parent()?;
        }
        let mut reads = BTreeMap::new();
        for statement in children(scope)
            .into_iter()
            .take_while(|s| s.end_byte() <= usage.start_byte())
        {
            if statement.kind() != "lexical_declaration"
                || self.file.name(statement, "kind") != Some("const")
            {
                continue;
            }
            for declaration in children(statement) {
                let pattern = field(declaration, "name")?;
                let value = field(declaration, "value")?;
                if pattern.kind() == "object_pattern" {
                    if let Some(base) = self.binding(value) {
                        for key in children(pattern)
                            .into_iter()
                            .filter(|n| n.kind() == "shorthand_property_identifier_pattern")
                        {
                            let key = self.file.text(key);
                            reads.insert(key, Self::append_static_key(base.clone(), key.into()));
                        }
                    }
                } else if self.file.text(pattern) == self.file.text(usage)
                    && value.kind() == "template_string"
                {
                    return children(value)
                        .into_iter()
                        .map(|part| match part.kind() {
                            "string_fragment" => Some(m::Expr::Literal {
                                value: self.file.text(part).into(),
                            }),
                            "template_substitution" => {
                                reads.get(self.file.text(first(part)?)).cloned()
                            }
                            _ => None,
                        })
                        .collect();
                }
            }
        }
        None
    }

    fn table_chain(&self, n: Ast<'_>) -> Option<m::Expr> {
        let text = self.file.text(n).trim();
        if self.table_template
            && n.kind() == "call_expression"
            && let Some(function) = field(n, "function")
            && self.file.name(function, "property") == Some("getValue")
            && let Some(receiver) = field(function, "object")
            && let Some(m::Expr::Binding { name, .. }) = self.named_read(self.file.text(receiver))
            && let Some(arguments) = field(n, "arguments")
            && let [key] = children(arguments).as_slice()
            && let Some(serde_json::Value::String(key)) = literal(self.file, *key)
        {
            return Some(m::Expr::Binding {
                name,
                path: vec!["values".into(), key],
            });
        }
        let rules = [
            (
                ".getRowModel().rows.length",
                &["rowModel", "rows", "length"][..],
            ),
            (
                ".getRowModel().rows?.length",
                &["rowModel", "rows", "length"][..],
            ),
            (
                ".getState().pagination.pageIndex",
                &["state", "pagination", "pageIndex"][..],
            ),
            (".getRowModel().rows", &["rowModel", "rows"][..]),
            (".getCanSort()", &["canSort"][..]),
            (".getVisibleLeafColumns()", &["visibleColumns"][..]),
            (".getHeaderGroups()", &["headerGroups"][..]),
            (".getVisibleCells()", &["visibleCells"][..]),
            (".getPageCount()", &["pageCount"][..]),
            (".getCanPreviousPage()", &["canPreviousPage"][..]),
            (".getCanNextPage()", &["canNextPage"][..]),
        ];
        for (suffix, path) in rules {
            let Some(base) = text.strip_suffix(suffix).map(str::trim) else {
                continue;
            };
            if !base
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            {
                continue;
            }
            let mut expr = self.named_read(base)?;
            for key in path {
                expr = Self::append_static_key(expr, (*key).into());
            }
            return Some(expr);
        }
        None
    }
    pub(crate) fn pure_host_scope(&self) -> crate::pure::HostScope {
        let mut names = BTreeMap::new();
        for (name, value) in &self.constants {
            names.insert(
                name.clone(),
                m::Expr::Literal {
                    value: value.clone(),
                },
            );
        }
        for slot in self.slots {
            names.insert(
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            );
        }
        for (name, list, path) in &self.items {
            names.insert(
                name.clone(),
                m::Expr::Item {
                    list: list.clone(),
                    path: path.clone(),
                },
            );
        }
        for scope in &self.bindings {
            for name in scope {
                names.insert(
                    name.clone(),
                    m::Expr::Binding {
                        name: name.clone(),
                        path: vec![],
                    },
                );
            }
        }
        crate::pure::HostScope {
            path: self.file.path.clone(),
            names,
        }
    }

    fn record_pure_diagnostics(&self, diagnostics: Vec<m::Diagnostic>) {
        if diagnostics.is_empty() {
            return;
        }
        let mut pending = self.pending_diagnostics.borrow_mut();
        for diagnostic in diagnostics {
            if !pending.contains(&diagnostic) {
                pending.push(diagnostic);
            }
        }
    }

    fn pure_expression(&self, n: Ast<'_>) -> Option<m::Expr> {
        let mut compiler = crate::pure::Compiler::new(self.files, Some(self.pure_host_scope()));
        let expr = if n.kind() == "call_expression" {
            compiler.compile_render_call(self.file, n)
        } else {
            compiler.compile_render_expression(self.file, n)
        };
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }

    fn pure_expression_lazy(&self, n: Ast<'_>) -> Option<m::Expr> {
        let mut compiler = crate::pure::Compiler::new(self.files, Some(self.pure_host_scope()));
        let expr = compiler.compile_render_expression_lazy(self.file, n);
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }

    fn pure_expression_with_locals(
        &self,
        n: Ast<'_>,
        locals: &BTreeMap<String, m::Expr>,
    ) -> Option<m::Expr> {
        if locals.is_empty() {
            return self.pure_expression(n);
        }
        let mut host = self.pure_host_scope();
        for (name, expr) in locals {
            host.names.insert(name.clone(), expr.clone());
        }
        let mut compiler = crate::pure::Compiler::new(self.files, Some(host.clone()));
        let expr = if n.kind() == "call_expression" {
            compiler.compile_render_call(self.file, n)
        } else {
            compiler
                .compile_render_expression(self.file, n)
                .or_else(|| {
                    let mut lazy = crate::pure::Compiler::new(self.files, Some(host.clone()));
                    let expr = lazy.compile_render_expression_lazy(self.file, n);
                    self.record_pure_diagnostics(lazy.take_diagnostics());
                    expr
                })
        };
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }

    /// Immutable values declared earlier in one statement block are local evidence, not
    /// runtime inputs. Compile them in source order so a later initializer can use the same
    /// bounded pure mechanism as a direct expression; unsupported initializers simply have
    /// no entry and therefore keep every dependent use opaque.
    fn const_local_expressions(
        &self,
        block: Ast<'_>,
        before: usize,
        depth: usize,
    ) -> BTreeMap<String, m::Expr> {
        let mut out = BTreeMap::new();
        if depth >= 8 {
            return out;
        }
        let mut declarators = Vec::new();
        for statement in children(block) {
            if statement.start_byte() >= before {
                break;
            }
            if !matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            ) || !statement
                .child(0)
                .is_some_and(|token| token.kind() == "const")
            {
                continue;
            }
            for declarator in children(statement) {
                if declarator.kind() == "variable_declarator" && declarator.start_byte() < before {
                    declarators.push(declarator);
                }
            }
        }
        declarators.sort_by_key(|declarator| declarator.start_byte());
        for declarator in declarators {
            let Some(pattern) = field(declarator, "name") else {
                continue;
            };
            if pattern.kind() != "identifier" {
                continue;
            }
            let name = self.file.text(pattern).to_owned();
            if crate::local_is_mutated(self.file, block, &name) {
                out.remove(&name);
                continue;
            }
            let Some(value) = field(declarator, "value").map(unwrap_expr) else {
                out.remove(&name);
                continue;
            };
            if mentions_identifier(self.file, value, &name) {
                out.remove(&name);
                continue;
            }
            if let Some(expr) = self
                .pure_expression_with_locals(value, &out)
                .filter(|expr| self.inlined_reads_in_scope(expr))
            {
                out.insert(name, expr);
            } else {
                out.remove(&name);
            }
        }
        out
    }

    pub(crate) fn expr(&self, node: Ast<'_>) -> m::Expr {
        let n = unwrap_expr(node);
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return expr;
        }
        if let Some(catalog) = self.message_catalog
            && let Some(expr) = crate::message_namespace::resolve_message_parent(
                catalog, self.files, self.file, n, self.slots,
            )
        {
            return expr;
        }
        if n.kind() == "template_string" {
            let parts = children(n);
            if parts.len() <= 32
                && parts
                    .iter()
                    .all(|p| matches!(p.kind(), "string_fragment" | "template_substitution"))
            {
                let mut text = m::Expr::Literal { value: "".into() };
                for part in parts {
                    let piece = if part.kind() == "string_fragment" {
                        m::Expr::Literal {
                            value: self.file.text(part).into(),
                        }
                    } else if let Some(value) = first(part) {
                        self.expr(value)
                    } else {
                        continue;
                    };
                    text = m::Expr::Binary {
                        operator: "+".into(),
                        left: Box::new(text),
                        right: Box::new(piece),
                    };
                }
                return text;
            }
        }
        if let Some(chain) = self.table_chain(n) {
            return chain;
        }
        if let Some(slot) = crate::module_state::call_slot(self.slots, self.file, n) {
            return m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            };
        }
        if let Some(value) = literal(self.file, n) {
            return m::Expr::Literal { value };
        }
        if let Some(component) = self.component
            && let Some(host) = crate::initial_media_query::host_expr(self.file, component, n)
        {
            return host;
        }
        if let Some(read) = self.binding(n) {
            return read;
        }
        if n.kind() == "object" {
            let parts = children(n);
            let mut base = None;
            let mut start = 0;
            if let Some(first_part) = parts.first()
                && first_part.kind() == "spread_element"
                && let Some(value) = first(*first_part)
            {
                base = Some(Box::new(self.expr(value)));
                start = 1;
            }
            let mut properties = BTreeMap::new();
            let mut supported = true;
            for child in parts.iter().skip(start) {
                match child.kind() {
                    "pair" => {
                        let Some(key) =
                            field(*child, "key").and_then(|key| object_key(self.file, key))
                        else {
                            supported = false;
                            break;
                        };
                        let Some(value) = field(*child, "value") else {
                            supported = false;
                            break;
                        };
                        properties.insert(key, self.expr(value));
                    }
                    "shorthand_property_identifier" => {
                        let key = self.file.text(*child).to_owned();
                        properties.insert(key, self.expr(*child));
                    }
                    _ => {
                        supported = false;
                        break;
                    }
                }
            }
            if supported {
                return if let Some(base) = base {
                    m::Expr::Record {
                        base: Some(base),
                        fields: properties,
                    }
                } else {
                    m::Expr::Object { properties }
                };
            }
        }
        if let Some(value) = self.static_value(n) {
            return m::Expr::Literal { value };
        }
        if let Some(config) = super::provider::config(self.files, self.file, n) {
            return config;
        }
        if let Some(expr) = self.project_switch_call(n, 0) {
            return expr;
        }
        if let Some(expr) = self.pure_expression(n) {
            return expr;
        }
        if let Some(structured) = self.structured_expr(n) {
            return structured;
        }
        let mut reads = vec![];
        let mut pending = children(n);
        pending.reverse();
        while let Some(c) = pending.pop() {
            if let Some(read) = self.binding(c) {
                push_direct_reads(&read, &mut reads);
            } else if !matches!(c.kind(), "arrow_function" | "function_expression") {
                pending.extend(children(c).into_iter().rev())
            }
        }
        let mut local_parameters = std::collections::BTreeSet::new();
        opaque_local_parameters(self.file, n, &mut local_parameters);
        if !local_parameters.is_empty() {
            reads.retain(|read| {
                !matches!(read, m::Expr::Binding { name, .. } if local_parameters.contains(name))
            });
        }
        m::Expr::Opaque {
            text: self.file.text(n).into(),
            reads,
        }
    }
    /// A closed binding pattern cannot read a declared prop it omits. An explicit
    /// rest binding or indirect access through arguments/eval keeps the old boundary.
    fn ignores_declared_prop(&self, target: &str, key: &str) -> bool {
        let Some((path, name)) = target.rsplit_once('#') else {
            return false;
        };
        let Some(file) = self.files.get(path) else {
            return false;
        };
        let Some((_, func)) = file.functions().into_iter().find(|(n, _)| *n == name) else {
            return false;
        };
        if file.text(func).contains("arguments") || file.text(func).contains("eval") {
            return false;
        }
        let Some(param) = field(func, "parameters").and_then(first) else {
            return false;
        };
        let Some(pattern) = field(param, "pattern").filter(|p| p.kind() == "object_pattern") else {
            return false;
        };
        let props = crate::slots::destructured_props(file, pattern);
        if props.len() != children(pattern).len() || props.iter().any(|prop| prop.key == key) {
            return false;
        }
        let Some(mut ty) = field(param, "type").map(unwrap_expr) else {
            return false;
        };
        let mut source = file.as_ref();
        if ty.kind() == "type_identifier" {
            let Some((owner, name)) = symbol(self.files, source, source.text(ty)) else {
                return false;
            };
            let Some(decl) = owner.declarations().into_iter().find(|n| {
                matches!(n.kind(), "interface_declaration" | "type_alias_declaration")
                    && owner.name(*n, "name") == Some(name)
            }) else {
                return false;
            };
            let Some(body) = field(decl, "body").or_else(|| field(decl, "value")) else {
                return false;
            };
            ty = body;
            source = owner;
        }
        matches!(ty.kind(), "object_type" | "interface_body")
            && children(ty).into_iter().any(|member| {
                member.kind() == "property_signature" && source.name(member, "name") == Some(key)
            })
    }
    /// Project a local JSX spread built from the component's named prop slots and
    /// explicit overrides. Escaped or previously used records remain unknown.
    fn forwarded_record(&self, usage: Ast<'_>, target: &str) -> Option<BTreeMap<String, m::Expr>> {
        if usage.kind() != "identifier" {
            return None;
        }
        let name = self.file.text(usage);
        let obj = enclosing_const(self.file, usage, name)?;
        if obj.kind() != "object" {
            return None;
        }
        let declaration = obj.parent()?;
        let binding_name = field(declaration, "name")?;
        let block = declaration.parent()?.parent()?;
        if block.kind() != "statement_block" {
            return None;
        }
        let mut pending = children(block);
        while let Some(n) = pending.pop() {
            if n == usage || n == binding_name {
                continue;
            }
            if matches!(n.kind(), "identifier" | "shorthand_property_identifier")
                && self.file.text(n) == name
            {
                return None;
            }
            pending.extend(children(n));
        }
        let members = children(obj);
        let (base, overrides) = members.split_first()?;
        if base.kind() != "spread_element"
            || first(*base).is_none_or(|v| {
                v.kind() != "identifier" || Some(self.file.text(v)) != self.props_object
            })
        {
            return None;
        }
        let accepted = &self.signatures[target];
        if accepted.iter().any(|s| s.name.starts_with("...")) {
            return None;
        }
        let accepts = |key: &str| {
            accepted
                .iter()
                .any(|s| s.kind == m::SlotKind::Prop && s.name == key)
        };
        let mut result: BTreeMap<_, _> = self
            .slots
            .iter()
            .filter(|s| s.kind == m::SlotKind::Prop && accepts(&s.name))
            .map(|s| {
                (
                    s.name.clone(),
                    m::Expr::Slot {
                        slot: s.id.clone(),
                        path: vec![],
                    },
                )
            })
            .collect();
        for member in overrides {
            let (key, value) = match member.kind() {
                "pair" => (
                    object_key(self.file, field(*member, "key")?)?,
                    self.expr(field(*member, "value")?),
                ),
                "shorthand_property_identifier" => (
                    self.file.text(*member).to_owned(),
                    self.named_read(self.file.text(*member))
                        .unwrap_or_else(|| self.expr(*member)),
                ),
                _ => return None,
            };
            if !accepts(&key) {
                return None;
            }
            result.insert(key, value);
        }
        Some(result)
    }
    /// A JSX spread of `condition ? object : object` whose arms are closed literals, nested
    /// conditionals of those literals, or an unknown value. Unknown values stay unresolved.
    fn conditional_object_spread(
        &self,
        node: Ast<'_>,
        target: &str,
    ) -> Option<Result<m::Expr, ()>> {
        let n = unwrap_expr(node);
        let n = if matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
            enclosing_const(self.file, n, self.file.text(n))?
        } else {
            n
        };
        let expr = self.conditional_spread_expr(n)?;
        Some(self.restrict_spread_props(expr, target))
    }
    fn conditional_spread_expr(&self, node: Ast<'_>) -> Option<m::Expr> {
        let n = unwrap_expr(node);
        if n.kind() != "ternary_expression" {
            return None;
        }
        let consequent = self.spread_arm(field(n, "consequence")?);
        let alternate = self.spread_arm(field(n, "alternative")?);
        if !expr_has_bounded_object(&consequent) && !expr_has_bounded_object(&alternate) {
            return None;
        }
        Some(m::Expr::Conditional {
            condition: Box::new(self.expr(field(n, "condition")?)),
            consequent: Box::new(consequent),
            alternate: Box::new(alternate),
        })
    }
    fn spread_arm(&self, node: Ast<'_>) -> m::Expr {
        let n = unwrap_expr(node);
        if let Some(properties) = self.closed_object(n) {
            return m::Expr::Object { properties };
        }
        if n.kind() == "ternary_expression"
            && let Some(expr) = self.conditional_spread_expr(n)
        {
            return expr;
        }
        self.expr(n)
    }
    /// Keys are visible and values may still be unknown. A nested spread or method is not closed.
    fn closed_object(&self, node: Ast<'_>) -> Option<BTreeMap<String, m::Expr>> {
        let n = unwrap_expr(node);
        if n.kind() != "object" {
            return None;
        }
        let mut properties = BTreeMap::new();
        for child in children(n) {
            match child.kind() {
                "pair" => {
                    let key = object_key(self.file, field(child, "key")?)?;
                    properties.insert(key, self.expr(field(child, "value")?));
                }
                "shorthand_property_identifier" => {
                    let key = self.file.text(child).to_owned();
                    properties.insert(key, self.expr(child));
                }
                _ => return None,
            }
        }
        Some(properties)
    }
    fn prop_accepted(&self, target: &str, key: &str) -> bool {
        self.signatures.get(target).is_some_and(|slots| {
            slots.iter().any(|slot| {
                slot.kind == m::SlotKind::Prop && (slot.name == key || slot.name.starts_with("..."))
            })
        })
    }
    fn restrict_spread_props(&self, expr: m::Expr, target: &str) -> Result<m::Expr, ()> {
        match expr {
            m::Expr::Object { properties } => {
                let mut kept = BTreeMap::new();
                for (key, value) in properties {
                    if self.prop_accepted(target, &key) {
                        kept.insert(key, value);
                    } else if !self.ignores_declared_prop(target, &key) {
                        return Err(());
                    }
                }
                Ok(m::Expr::Object { properties: kept })
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => Ok(m::Expr::Conditional {
                condition,
                consequent: Box::new(self.restrict_spread_props(*consequent, target)?),
                alternate: Box::new(self.restrict_spread_props(*alternate, target)?),
            }),
            other => Ok(other),
        }
    }

    fn use_render_props<'tree>(
        &mut self,
        input: Option<Ast<'tree>>,
        id: &str,
    ) -> Result<UseRenderProps<'tree>, ()> {
        let mut out = UseRenderProps::default();
        let Some(input) = input else {
            return Ok(out);
        };
        if input.kind() != "object" {
            return Err(());
        }
        let mut spreads = 0usize;
        let mut trailing = BTreeMap::new();
        for member in children(input) {
            match member.kind() {
                "pair" => {
                    let Some(key) = field(member, "key").and_then(|key| object_key(self.file, key))
                    else {
                        return Err(());
                    };
                    let Some(value) = field(member, "value") else {
                        return Err(());
                    };
                    let value = unwrap_expr(value);
                    let expr = if key == "children" {
                        self.jsx_prop_template(value, format!("{id}.prop.children"))
                            .unwrap_or_else(|| self.expr(value))
                    } else if key == "className" {
                        self.class_input(value)
                    } else {
                        self.expr(value)
                    };
                    if key == "className" {
                        out.class_name = Some((value, expr.clone()));
                    } else if key == "style" {
                        out.style = Some((value, expr.clone()));
                    } else if key == "children" {
                        out.children = Some(expr.clone());
                    }
                    out.values.insert(key.clone(), expr.clone());
                    trailing.insert(key, expr);
                }
                "shorthand_property_identifier" => {
                    let key = self.file.text(member).to_owned();
                    let expr = if key == "className" {
                        self.class_input(member)
                    } else {
                        self.expr(member)
                    };
                    if key == "className" {
                        out.class_name = Some((member, expr.clone()));
                    } else if key == "style" {
                        out.style = Some((member, expr.clone()));
                    } else if key == "children" {
                        out.children = Some(expr.clone());
                    }
                    out.values.insert(key.clone(), expr.clone());
                    trailing.insert(key, expr);
                }
                "spread_element" => {
                    out.open_class = true;
                    if let Some(value) = first(member) {
                        if !trailing.is_empty() {
                            out.prop_sources.push(m::Expr::Object {
                                properties: std::mem::take(&mut trailing),
                            });
                        }
                        let spread = self.spread_arm(value);
                        out.values.insert(format!("...{spreads}"), spread.clone());
                        out.prop_sources.push(spread);
                        spreads += 1;
                    }
                }
                _ => return Err(()),
            }
        }
        out.trailing_props = trailing;
        Ok(out)
    }

    fn mark_stylesheet_needs_build(&self, el: &mut m::Element) {
        if self.built.is_some() || !self.stylesheet_needs_build {
            return;
        }
        for declaration in &mut el.style {
            if declaration.from.syntax == m::StyleSyntax::Stylesheet
                && !declaration.from.location.file.ends_with(".module.css")
            {
                declaration.value = m::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: crate::css_source::NEEDS_BUILD_REASON.into(),
                    refinement: None,
                };
                declaration.cascade = None;
            }
        }
    }

    fn apply_sheet_classes(&mut self, open: Ast<'_>, el: &mut m::Element, classes: Option<&str>) {
        let sheets: Vec<&style::built::Sheet<'_>> = if let Some(sheet) = self.built {
            vec![sheet]
        } else {
            self.sources.iter().collect()
        };
        for sheet in sheets {
            sheet.apply_classes(
                self.file,
                open,
                el,
                classes,
                self.model.built_css_cascade.as_mut(),
            );
        }
        self.mark_stylesheet_needs_build(el);
    }

    fn ensure_unresolved_class(&self, el: &mut m::Element, text: &str, location: m::Location) {
        if el
            .unresolved_style
            .iter()
            .any(|item| item.syntax == m::StyleSyntax::Class)
        {
            return;
        }
        let reason = if self.built.is_none() && self.stylesheet_needs_build {
            crate::css_source::NEEDS_BUILD_REASON
        } else {
            "Unsupported style syntax"
        };
        el.unresolved_style.push(m::UnresolvedStyle {
            css_property: None,
            syntax: m::StyleSyntax::Class,
            text: text.into(),
            reason: reason.into(),
            location,
        });
    }

    fn default_render_element(
        &mut self,
        open: Ast<'_>,
        (id, tag): (String, String),
        prop_sources: Vec<m::Expr>,
        values: BTreeMap<String, m::Expr>,
        hook: &UseRenderProps<'_>,
        location: &m::Location,
    ) -> m::Node {
        let mut el = m::Element {
            prop_sources,
            id,
            tag,
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            class_evidence: None,
            props: values,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        };
        if let Some((value, _)) = &hook.style {
            style::value_attribute(
                self.file,
                false,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                &mut el,
            );
        }
        if let Some((value, _)) = &hook.class_name {
            style::value_attribute(
                self.file,
                true,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                &mut el,
            );
        }
        let class_text = if hook.open_class {
            None
        } else {
            match &hook.class_name {
                None => Some(String::new()),
                Some((_, expr)) => static_class_text(expr),
            }
        };
        if class_text.is_none() {
            let (text, location) = hook.class_name.as_ref().map_or_else(
                || ("useRender props className".to_owned(), location.clone()),
                |(value, _)| (self.file.text(*value).to_owned(), self.file.loc(*value)),
            );
            self.ensure_unresolved_class(&mut el, &text, location);
        }
        self.apply_sheet_classes(open, &mut el, class_text.as_deref());
        if class_text.is_some() {
            el.unresolved_style
                .retain(|item| item.syntax != m::StyleSyntax::Class);
        }
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
        m::Node::Element(el)
    }

    fn reapply_intrinsic_merge_styles(
        &mut self,
        source: Ast<'_>,
        el: &mut m::Element,
        hook: &UseRenderProps<'_>,
    ) {
        el.style.clear();
        el.unresolved_style.clear();
        let open = tag(source);
        if let Some((value, _)) = &hook.style {
            style::value_attribute(
                self.file,
                false,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                el,
            );
        }
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() != "jsx_attribute" {
                continue;
            }
            let Some(key) = first(attribute).map(|key| self.file.text(key)) else {
                continue;
            };
            if key == "style" || key == "className" {
                style::attribute(self.file, attribute, self.stylesheet_needs_build, el);
            }
        }
        if let Some((value, _)) = &hook.class_name {
            style::value_attribute(
                self.file,
                true,
                Some(*value),
                self.file.text(*value),
                self.file.loc(*value),
                self.stylesheet_needs_build,
                el,
            );
        }
        let class_text = if hook.open_class {
            None
        } else {
            match el.props.get("className") {
                None => Some(String::new()),
                Some(expr) => static_class_text(expr),
            }
        };
        if class_text.is_none() {
            let (text, location) = hook.class_name.as_ref().map_or_else(
                || ("useRender merged className".to_owned(), el.location.clone()),
                |(value, _)| (self.file.text(*value).to_owned(), self.file.loc(*value)),
            );
            self.ensure_unresolved_class(el, &text, location);
        }
        self.apply_sheet_classes(open, el, class_text.as_deref());
        if class_text.is_some() {
            el.unresolved_style
                .retain(|item| item.syntax != m::StyleSyntax::Class);
        }
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
    }

    fn merge_rendered_node(
        &mut self,
        source: Ast<'_>,
        node: m::Node,
        hook: &UseRenderProps<'_>,
    ) -> m::Node {
        match node {
            m::Node::Element(mut el) => {
                let render_class = el.props.get("className").cloned();
                let render_style = el.props.get("style").cloned();
                let render_has_children =
                    !el.children.is_empty() || el.props.contains_key("children");
                for (key, value) in &hook.values {
                    if key == "className" {
                        continue;
                    }
                    if key == "style" {
                        continue;
                    }
                    if key == "children" {
                        if !render_has_children {
                            el.props.entry(key.clone()).or_insert_with(|| value.clone());
                        }
                        continue;
                    }
                    if key == "ref" {
                        let mut reads = Vec::new();
                        push_direct_reads(value, &mut reads);
                        let merged = m::Expr::Opaque {
                            text: "useRender ref merging is unresolved".into(),
                            reads,
                        };
                        el.props.insert(key.clone(), merged);
                        continue;
                    }
                    if key.starts_with("on")
                        && key.chars().nth(2).is_some_and(|c| c.is_uppercase())
                        && el.props.contains_key(key)
                    {
                        let render = el.props.get(key).cloned().unwrap_or_else(|| value.clone());
                        el.props
                            .insert(key.clone(), event_merge_expr(&render, value));
                        continue;
                    }
                    el.props.entry(key.clone()).or_insert_with(|| value.clone());
                }
                if let Some(class_name) =
                    joined_class_expr(render_class, hook.values.get("className").cloned())
                {
                    el.props.insert("className".into(), class_name);
                }
                match (hook.values.get("style"), render_style) {
                    (Some(internal), Some(render)) => {
                        el.props
                            .insert("style".into(), object_merge_expr(internal, &render));
                    }
                    (Some(internal), None) => {
                        el.props.insert("style".into(), internal.clone());
                    }
                    _ => {}
                }
                if el.module.is_none() && el.tag.starts_with(char::is_lowercase) {
                    self.reapply_intrinsic_merge_styles(source, &mut el, hook);
                }
                m::Node::Element(el)
            }
            m::Node::Instance(mut instance) => {
                let render_has_children =
                    !instance.children.is_empty() || instance.props.contains_key("children");
                for (key, value) in &hook.values {
                    if key == "children" {
                        if !render_has_children {
                            instance
                                .props
                                .entry(key.clone())
                                .or_insert_with(|| value.clone());
                        }
                    } else if key == "className" {
                        let render = instance.props.get(key).cloned();
                        if let Some(class_name) = joined_class_expr(render, Some(value.clone())) {
                            instance.props.insert(key.clone(), class_name);
                        }
                    } else if key == "style" {
                        if let Some(render) = instance.props.get(key).cloned() {
                            instance
                                .props
                                .insert(key.clone(), object_merge_expr(value, &render));
                        } else {
                            instance.props.insert(key.clone(), value.clone());
                        }
                    } else {
                        instance
                            .props
                            .entry(key.clone())
                            .or_insert_with(|| value.clone());
                    }
                }
                m::Node::Instance(instance)
            }
            other => other,
        }
    }

    /// Lower the documented Base UI render-delegation hook without running it. The rule
    /// covers element selection and the element-prop merge fixed by the public documentation:
    /// <https://base-ui.com/react/utils/use-render> and
    /// <https://base-ui.com/react/handbook/composition>. Callback renders, ref merging and
    /// conversion of state to data attributes stay outside this syntax-only rule.
    fn use_render(&mut self, n: Ast<'_>, id: String) -> Option<m::Node> {
        self.use_render_rule.as_ref()?;
        let function = field(n, "function")?;
        if function.kind() != "identifier" {
            return None;
        }
        let (module, symbol) = self.file.bindings.get(self.file.text(function))?;
        if module != "@base-ui/react/use-render" || symbol != "useRender" {
            return None;
        }
        let arguments = field(n, "arguments")?;
        let config = first(arguments).map(unwrap_expr)?;
        if config.kind() != "object" {
            return None;
        }
        let location = self.file.loc(n);
        if object_property(self.file, config, "enabled")
            .and_then(|value| literal(self.file, value))
            .is_some_and(|value| value == false)
        {
            return Some(m::Node::Fragment(m::Fragment {
                provides: None,
                id,
                children: vec![],
                location,
            }));
        }
        let hook = match self.use_render_props(object_property(self.file, config, "props"), &id) {
            Ok(props) => props,
            Err(()) => {
                return Some(self.placeholder(n, id, "useRender props are unresolved"));
            }
        };
        let render_value = object_property(self.file, config, "render");
        let on = render_value
            .map(|value| self.expr(value))
            .unwrap_or(m::Expr::Undefined);
        let default_tag = object_property(self.file, config, "defaultTagName")
            .and_then(|value| literal(self.file, value))
            .and_then(|value| value.as_str().map(str::to_owned));
        let mut default_values = hook.trailing_props.clone();
        let mut default_sources = hook.prop_sources.clone();
        reidentify_values(
            &mut default_values,
            &format!("{id}.prop.children"),
            &format!("{id}.default.prop.children"),
        );
        for source in &mut default_sources {
            reidentify_expr(
                source,
                &format!("{id}.prop.children"),
                &format!("{id}.default.prop.children"),
            );
        }
        let default_element = if let Some(default_tag) = default_tag {
            self.default_render_element(
                n,
                (format!("{id}.default"), default_tag),
                default_sources,
                default_values,
                &hook,
                &location,
            )
        } else {
            m::Node::CreateElement(m::CreateElement {
                id: format!("{id}.default"),
                render_delegate: false,
                tag: object_property(self.file, config, "defaultTagName")
                    .map(|value| self.expr(value))
                    .unwrap_or(m::Expr::Undefined),
                props: if default_sources.is_empty() {
                    default_values
                } else {
                    hook.values.clone()
                },
                children: vec![],
                location: location.clone(),
            })
        };
        let rendered = match render_value.map(unwrap_expr) {
            Some(value) if matches!(value.kind(), "jsx_element" | "jsx_self_closing_element") => {
                let lowered = self.node(value, format!("{id}.rendered"));
                self.merge_rendered_node(value, lowered, &hook)
            }
            Some(value) => {
                let expr = self.expr(value);
                if let m::Expr::Slot { path, .. } = &expr
                    && path.is_empty()
                {
                    m::Node::CreateElement(m::CreateElement {
                        id: format!("{id}.rendered"),
                        render_delegate: true,
                        tag: expr,
                        props: hook.values.clone(),
                        children: vec![],
                        location: location.clone(),
                    })
                } else {
                    self.placeholder(
                        value,
                        format!("{id}.rendered"),
                        "useRender render value is unresolved",
                    )
                }
            }
            None => self.placeholder(
                n,
                format!("{id}.rendered"),
                "useRender render value is unresolved",
            ),
        };
        Some(m::Node::Branch(m::Branch {
            id,
            on,
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![rendered],
                },
                m::Arm {
                    when: m::Match::Otherwise,
                    children: vec![default_element],
                },
            ],
            location,
        }))
    }

    fn placeholder(&self, n: Ast<'_>, id: String, reason: &str) -> m::Node {
        m::Node::Placeholder(m::Placeholder {
            id,
            reason: reason.into(),
            subject: None,
            location: self.file.loc(n),
        })
    }
    pub fn node(&mut self, node: Ast<'_>, id: String) -> m::Node {
        let n = unwrap_expr(node);
        if n.has_error() {
            return self.placeholder(n, id, "Incomplete TSX syntax");
        }
        if id.bytes().filter(|b| *b == b'.').count() > 128 {
            return self.placeholder(n, id, "Nesting limit reached");
        }
        let loc = self.file.loc(n);
        if self.table_template
            && let Some(parts) = self.local_template_parts(n)
        {
            return m::Node::Text(m::Text {
                id,
                parts,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && node.kind() == "jsx_expression"
            && let Some((condition, content)) = crate::class_view::conditional_local(self.file, n)
        {
            let on = self.expr(condition);
            return m::Node::Branch(m::Branch {
                on,
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: vec![self.node(content, format!("{id}.0.0"))],
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: vec![],
                    },
                ],
                id,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && let Some((condition, consequent, alternate)) =
                crate::jsx_locals::proven_conditional_jsx_at_use(self.file, n)
        {
            let on = self.expr(condition);
            let arm_children = |renderer: &mut Self, node: Option<Ast<'_>>, suffix: &str| {
                node.map(|node| renderer.node(node, format!("{id}.{suffix}")))
                    .into_iter()
                    .collect()
            };
            return m::Node::Branch(m::Branch {
                on,
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: arm_children(self, consequent, "0.0"),
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: arm_children(self, alternate, "1.0"),
                    },
                ],
                id,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && let Some(value) = crate::jsx_locals::proven_jsx_at_use(self.file, n)
        {
            let key = value.id();
            if !self.jsx_const_uses.contains(&key) {
                self.jsx_const_uses.push(key);
                let lowered = self.node(value, id);
                self.jsx_const_uses.pop();
                return lowered;
            }
        }
        if n.kind() == "identifier"
            && let Some(initial) = Self::unique_declarator(self.file, self.file.text(n))
                .and_then(|declarator| field(declarator, "value"))
                .filter(|value| value.id() != n.id())
            && let Some(lowered) = self.use_render(unwrap_expr(initial), id.clone())
        {
            return lowered;
        }
        if let m::Expr::Slot { slot, path } = self.expr(n)
            && path.is_empty()
            && let Some(slot) = self
                .slots
                .iter()
                .find(|candidate| candidate.id == slot && candidate.ty == m::TypeRef::Node)
        {
            return m::Node::Outlet(m::Outlet {
                id,
                slot: slot.id.clone(),
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(rendered) = self.use_render(n, id.clone())
        {
            return rendered;
        }
        if n.kind() == "call_expression"
            && let Some(invoke) = self.flex_render(n, &id)
        {
            return invoke;
        }
        if n.kind() == "call_expression" && self.is_react_create_element(n) {
            return self.create_element(n, id);
        }
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return m::Node::Text(m::Text {
                id,
                parts: vec![expr],
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(value) = crate::catalog::lookup(self.files, self.file, n)
        {
            return m::Node::Text(m::Text {
                id,
                parts: vec![m::Expr::Literal { value }],
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(function) = field(n, "function").filter(|f| f.kind() == "identifier")
            && let Some(slot) = self
                .slots
                .iter()
                .find(|slot| slot.name == self.file.text(function))
        {
            let arguments = field(n, "arguments")
                .map(children)
                .unwrap_or_default()
                .into_iter()
                .map(|argument| self.expr(argument))
                .collect();
            return m::Node::Invoke(m::Invoke {
                id,
                callee: m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
                arguments,
                location: loc,
            });
        }
        if matches!(n.kind(), "arrow_function" | "function_expression") {
            return self.render_function(n, id);
        }
        match n.kind() {
            "jsx_element" | "jsx_self_closing_element" => self.element(n, id),
            "ternary_expression" | "binary_expression"
                if n.kind() == "ternary_expression"
                    || self.file.name(n, "operator") == Some("&&") =>
            {
                let cond = field(n, "condition").or_else(|| field(n, "left"));
                let yes = field(n, "consequence").or_else(|| field(n, "right"));
                let (Some(cond), Some(yes)) = (cond, yes) else {
                    return self.placeholder(n, id, "Incomplete branch");
                };
                let (on, when) = match (
                    self.file.name(cond, "operator"),
                    field(cond, "left"),
                    field(cond, "right").and_then(|v| literal(self.file, v)),
                ) {
                    (Some("==="), Some(left), Some(value)) => {
                        (self.expr(left), m::Match::Equals(value))
                    }
                    _ => (self.expr(cond), m::Match::Truthy(true)),
                };
                let mut arms = vec![m::Arm {
                    when,
                    children: vec![self.node(yes, format!("{id}.0.0"))],
                }];
                arms.push(m::Arm {
                    when: m::Match::Otherwise,
                    children: field(n, "alternative")
                        .map(|c| self.node(c, format!("{id}.1.0")))
                        .into_iter()
                        .collect(),
                });
                m::Node::Branch(m::Branch {
                    id,
                    on,
                    arms,
                    location: loc,
                })
            }
            "call_expression"
                if field(n, "function").and_then(|f| self.file.name(f, "property"))
                    == Some("map") =>
            {
                self.list(n, id)
            }
            "call_expression" => {
                if let Some(expr) = self.pure_expression(n) {
                    m::Node::Text(m::Text {
                        id,
                        parts: vec![expr],
                        location: loc,
                    })
                } else if self.table_chain(n).is_none()
                    && let Some(function) = field(n, "function")
                    && function.kind() == "member_expression"
                    && let Some(callee) = self.binding(function)
                {
                    m::Node::Invoke(m::Invoke {
                        id,
                        callee,
                        arguments: field(n, "arguments")
                            .map(children)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|argument| self.expr(argument))
                            .collect(),
                        location: loc,
                    })
                } else {
                    m::Node::Text(m::Text {
                        id,
                        parts: vec![self.expr(n)],
                        location: loc,
                    })
                }
            }
            "jsx_text" => m::Node::Text(m::Text {
                id,
                parts: vec![m::Expr::Literal {
                    value: self.file.text(n).into(),
                }],
                location: loc,
            }),
            _ => m::Node::Text(m::Text {
                id,
                parts: vec![self.expr(n)],
                location: loc,
            }),
        }
    }
    fn list(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let source = field(n, "function").and_then(|f| field(f, "object"));
        let callback = field(n, "arguments").and_then(first);
        let Some((source, callback)) = source
            .zip(callback)
            .filter(|(_, c)| c.kind() == "arrow_function")
        else {
            return self.placeholder(n, id, "Unsupported map callback");
        };
        let first_parameter = field(callback, "parameter").or_else(|| {
            field(callback, "parameters")
                .and_then(first)
                .map(|p| self.pattern_node(p))
        });
        let Some((param, body)) = first_parameter.zip(crate::symbols::returned(callback)) else {
            return self.placeholder(n, id, "Unsupported map template");
        };
        let source = self.expr(source);
        let ty = if let m::Expr::Slot { slot, path } = &source
            && path.is_empty()
            && let Some(m::TypeRef::Array { item }) =
                self.slots.iter().find(|s| &s.id == slot).map(|s| &s.ty)
        {
            (**item).clone()
        } else {
            unknown()
        };
        let (item, bound) = self.bind_list_parameter(param, &id);
        if bound.is_empty() {
            return self.placeholder(n, id, "Unsupported map template");
        }
        for (name, path) in &bound {
            self.items.push((name.clone(), id.clone(), path.clone()));
        }
        self.item_types.insert(id.clone(), ty.clone());
        let key = attr(self.file, tag(body), "key").map(|n| self.expr(n));
        let child = self.node(body, format!("{id}.0"));
        for _ in &bound {
            self.items.pop();
        }
        self.item_types.remove(&id);
        m::Node::List(m::List {
            id,
            source,
            item,
            item_type: ty,
            key,
            children: vec![child],
            location: self.file.loc(n),
        })
    }
    /// Bind one map item parameter. Additional positional parameters (commonly the index)
    /// are outside the schema's list item binding; their uses simply remain unresolved.
    fn bind_list_parameter(
        &self,
        pattern: Ast<'_>,
        _list: &str,
    ) -> (String, Vec<(String, Vec<String>)>) {
        let mut bound = Vec::new();
        match pattern.kind() {
            "identifier" => {
                let name = self.file.text(pattern).to_owned();
                bound.push((name.clone(), Vec::new()));
                (name, bound)
            }
            "object_pattern" => {
                for child in children(pattern) {
                    match child.kind() {
                        "shorthand_property_identifier_pattern" => {
                            let name = self.file.text(child).to_owned();
                            bound.push((name.clone(), vec![name]));
                        }
                        "pair_pattern" => {
                            let Some(key) =
                                field(child, "key").and_then(|key| object_key(self.file, key))
                            else {
                                continue;
                            };
                            let value = field(child, "value").unwrap_or(child);
                            let value = if value.kind() == "assignment_pattern" {
                                field(value, "left").unwrap_or(value)
                            } else {
                                value
                            };
                            if matches!(
                                value.kind(),
                                "identifier" | "shorthand_property_identifier_pattern"
                            ) {
                                bound.push((self.file.text(value).to_owned(), vec![key]));
                            }
                        }
                        // Default initializers change the value when the item field is absent.
                        // They need a real fallback expression rather than a plain item path.
                        "object_assignment_pattern" => {}
                        _ => {}
                    }
                }
                ("item".into(), bound)
            }
            "array_pattern" => {
                for (index, child) in children(pattern).into_iter().enumerate() {
                    if child.kind() == "assignment_pattern" {
                        continue;
                    }
                    if matches!(
                        child.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    ) {
                        bound.push((self.file.text(child).to_owned(), vec![index.to_string()]));
                    }
                }
                ("item".into(), bound)
            }
            _ => ("item".into(), bound),
        }
    }
    fn parameter_nodes<'a>(&self, f: Ast<'a>) -> Vec<Ast<'a>> {
        if let Some(parameter) = field(f, "parameter") {
            return vec![parameter];
        }
        field(f, "parameters")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|parameter| {
                matches!(
                    parameter.kind(),
                    "required_parameter" | "optional_parameter" | "identifier" | "object_pattern"
                )
            })
            .collect()
    }
    fn pattern_node<'a>(&self, parameter: Ast<'a>) -> Ast<'a> {
        field(parameter, "pattern")
            .or_else(|| field(parameter, "name"))
            .unwrap_or(parameter)
    }
    fn binding_pattern(&self, parameter: Ast<'_>) -> Option<m::BindingPattern> {
        let pattern = self.pattern_node(parameter);
        if pattern.kind() == "identifier" {
            return Some(m::BindingPattern::Identifier {
                name: self.file.text(pattern).into(),
            });
        }
        if pattern.kind() != "object_pattern" {
            return None;
        }
        let mut properties = BTreeMap::new();
        for binding in children(pattern) {
            match binding.kind() {
                "shorthand_property_identifier_pattern" => {
                    let name = self.file.text(binding);
                    properties.insert(name.into(), name.into());
                }
                "pair_pattern" | "object_assignment_pattern" => {
                    let key = field(binding, "key")
                        .and_then(|key| object_key(self.file, key))
                        .or_else(|| first(binding).map(|key| self.file.text(key).to_owned()))?;
                    let value = field(binding, "value").or_else(|| field(binding, "right"))?;
                    let value = if value.kind() == "assignment_pattern" {
                        field(value, "left")?
                    } else {
                        value
                    };
                    if !matches!(
                        value.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    ) {
                        return None;
                    }
                    properties.insert(key, self.file.text(value).into());
                }
                _ => return None,
            }
        }
        (!properties.is_empty()).then_some(m::BindingPattern::Object {
            properties,
            rest: None,
            defaults: BTreeMap::new(),
            unsupported_defaults: Default::default(),
        })
    }
    pub(crate) fn render_function(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let parameters = self.parameter_nodes(n);
        let mut patterns = Vec::new();
        for parameter in parameters {
            let Some(pattern) = self.binding_pattern(parameter) else {
                return self.placeholder(n, id, "Unsupported render function parameters");
            };
            patterns.push(pattern);
        }
        let names = patterns
            .iter()
            .flat_map(|pattern| match pattern {
                m::BindingPattern::Identifier { name } => vec![name.clone()],
                m::BindingPattern::Rest { name } => vec![name.clone()],
                m::BindingPattern::Object { properties, .. } => {
                    properties.values().cloned().collect()
                }
                m::BindingPattern::Array { items, rest } => {
                    items.iter().cloned().chain(rest.iter().cloned()).collect()
                }
                m::BindingPattern::Default { pattern, .. } => {
                    let mut names = std::collections::BTreeSet::new();
                    push_binding_pattern_names(pattern, &mut names);
                    names.into_iter().collect()
                }
            })
            .collect::<std::collections::BTreeSet<_>>();
        let Some(body) = crate::symbols::returned(n) else {
            return self.placeholder(n, id, "Unsupported render function body");
        };
        self.bindings.push(names);
        let child = self.node(body, format!("{id}.0"));
        self.bindings.pop();
        m::Node::RenderFunction(m::RenderFunction {
            id,
            parameters: patterns,
            children: vec![child],
            location: self.file.loc(n),
        })
    }
    fn is_react_create_element(&self, n: Ast<'_>) -> bool {
        let Some(function) = field(n, "function") else {
            return false;
        };
        if function.kind() == "identifier" {
            return self
                .file
                .bindings
                .get(self.file.text(function))
                .is_some_and(|(module, export)| module == "react" && export == "createElement");
        }
        function.kind() == "member_expression"
            && self.file.name(function, "property") == Some("createElement")
            && field(function, "object").is_some_and(|object| {
                object.kind() == "identifier"
                    && self.file.bindings.get(self.file.text(object)).is_some_and(
                        |(module, export)| {
                            module == "react" && matches!(export.as_str(), "default" | "*")
                        },
                    )
            })
    }
    fn unique_declarator<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
        let mut pending = vec![file.tree.root_node()];
        let mut found = None;
        while let Some(node) = pending.pop() {
            if node.kind() == "variable_declarator"
                && field(node, "name").is_some_and(|n| file.text(n) == name)
            {
                if found.is_some() {
                    return None;
                }
                found = Some(node);
            }
            pending.extend(children(node));
        }
        found
    }
    fn expression_child(&mut self, node: Ast<'_>, id: String, depth: usize) -> m::Node {
        let n = unwrap_expr(node);
        if depth < 8 && n.kind() == "identifier" {
            let name = self.file.text(n);
            if let Some(initial) = Self::unique_declarator(self.file, name)
                .and_then(|declarator| field(declarator, "value"))
                .filter(|value| value.id() != n.id())
            {
                return self.expression_child(initial, id, depth + 1);
            }
        }
        self.node(n, id)
    }
    fn create_element(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let arguments = field(n, "arguments").map(children).unwrap_or_default();
        let Some(tag) = arguments.first() else {
            return self.placeholder(n, id, "Incomplete createElement");
        };
        let mut props = BTreeMap::new();
        if let Some(object) = arguments.get(1).map(|v| unwrap_expr(*v)) {
            if object.kind() == "object" {
                for (key, value) in object_entries(self.file, object) {
                    props.insert(key, self.expr(value));
                }
            } else if !matches!(object.kind(), "null") {
                return self.placeholder(n, id, "Unsupported createElement props");
            }
        }
        let children = arguments
            .iter()
            .skip(2)
            .enumerate()
            .map(|(index, child)| self.expression_child(*child, format!("{id}.{index}"), 0))
            .collect();
        m::Node::CreateElement(m::CreateElement {
            id,
            render_delegate: false,
            tag: self.expr(*tag),
            props,
            children,
            location: self.file.loc(n),
        })
    }
    fn child_nodes(&mut self, n: Ast<'_>, id: &str) -> Vec<m::Node> {
        let mut nodes = Vec::new();
        for c in children(n).into_iter().filter(|c| {
            !(matches!(c.kind(), "jsx_opening_element" | "jsx_closing_element")
                || c.kind() == "jsx_expression" && first(*c).is_none())
        }) {
            if n.kind() == "jsx_self_closing_element" {
                break;
            }
            nodes.push(self.node(c, format!("{id}.{}", nodes.len())));
        }
        nodes
    }
    fn element(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let open = tag(n);
        let Some(name) = self.file.name(open, "name") else {
            return m::Node::Fragment(m::Fragment {
                provides: None,
                children: self.child_nodes(n, &id),
                id,
                location: self.file.loc(n),
            });
        };
        // A local choice of native tags preserves the same attributes and children on both arms.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
            && choice.kind() == "ternary_expression"
            && let (Some(condition), Some(yes), Some(no)) = (
                field(choice, "condition"),
                field(choice, "consequence"),
                field(choice, "alternative"),
            )
            && let (Some(serde_json::Value::String(yes)), Some(serde_json::Value::String(no))) =
                (literal(self.file, yes), literal(self.file, no))
            && [yes.as_str(), no.as_str()]
                .iter()
                .all(|tag| !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase()))
        {
            return m::Node::Branch(m::Branch {
                on: self.expr(condition),
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: vec![self.named_element(n, format!("{id}.0.0"), &yes)],
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: vec![self.named_element(n, format!("{id}.1.0"), &no)],
                    },
                ],
                id,
                location: self.file.loc(n),
            });
        }
        // A mixed choice between a native host and a component expression is likewise a
        // runtime branch. Choosing the native fallback for every invocation would invent
        // the wrong host when the component arm is selected.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
            && choice.kind() == "ternary_expression"
            && let (Some(condition), Some(yes), Some(no)) = (
                field(choice, "condition"),
                field(choice, "consequence"),
                field(choice, "alternative"),
            )
        {
            let native_arm = |node: Ast<'_>| {
                literal(self.file, node).and_then(|value| match value {
                    serde_json::Value::String(tag)
                        if !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase()) =>
                    {
                        Some(tag)
                    }
                    _ => None,
                })
            };
            let component_arm = |node: Ast<'_>| {
                let node = unwrap_expr(node);
                matches!(node.kind(), "identifier" | "member_expression")
                    .then(|| self.file.text(node).to_owned())
                    .filter(|name| name.starts_with(char::is_uppercase) || name.contains('.'))
            };
            let yes_native = native_arm(yes);
            let no_native = native_arm(no);
            if yes_native.is_some() != no_native.is_some() {
                let (native_first, native_tag, component) = if let Some(tag) = yes_native {
                    (true, tag, component_arm(no))
                } else {
                    (false, no_native.unwrap_or_default(), component_arm(yes))
                };
                let location = self.file.loc(n);
                let on = self.expr(condition);
                let native_arm_index = if native_first { 0 } else { 1 };
                let component_arm_index = 1 - native_arm_index;
                let native_node =
                    self.named_element(n, format!("{id}.{native_arm_index}.0"), &native_tag);
                let component_node = match component {
                    Some(component) => {
                        self.named_element(n, format!("{id}.{component_arm_index}.0"), &component)
                    }
                    None => self.placeholder(
                        n,
                        format!("{id}.{component_arm_index}.0"),
                        "Unresolved component",
                    ),
                };
                let (truthy_node, otherwise_node) = if native_first {
                    (native_node, component_node)
                } else {
                    (component_node, native_node)
                };
                return m::Node::Branch(m::Branch {
                    on,
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![truthy_node],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![otherwise_node],
                        },
                    ],
                    id,
                    location,
                });
            }
        }
        // A local choice among imported components is likewise a branch, not a placeholder.
        // Only closed literal arms are expanded; an open expression remains unresolved.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
        {
            let component_name = |node: Ast<'_>| {
                let node = unwrap_expr(node);
                (node.kind() == "identifier")
                    .then(|| self.file.text(node).to_owned())
                    .filter(|candidate| {
                        candidate.starts_with(char::is_uppercase)
                            && (self.file.bindings.contains_key(candidate)
                                || self.component(candidate).is_some())
                    })
            };
            if choice.kind() == "ternary_expression"
                && let (Some(condition), Some(yes), Some(no)) = (
                    field(choice, "condition"),
                    field(choice, "consequence"),
                    field(choice, "alternative"),
                )
                && let (Some(yes), Some(no)) = (component_name(yes), component_name(no))
            {
                return m::Node::Branch(m::Branch {
                    on: self.expr(condition),
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![self.named_element(n, format!("{id}.0.0"), &yes)],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![self.named_element(n, format!("{id}.1.0"), &no)],
                        },
                    ],
                    id,
                    location: self.file.loc(n),
                });
            }
            if choice.kind() == "subscript_expression"
                && let (Some(object), Some(index)) = (
                    field(choice, "object").map(unwrap_expr),
                    field(choice, "index"),
                )
                && object.kind() == "object"
            {
                let mut arms = Vec::new();
                for pair in children(object) {
                    if pair.kind() != "pair" {
                        arms.clear();
                        break;
                    }
                    let Some(key) = field(pair, "key").and_then(|key| object_key(self.file, key))
                    else {
                        arms.clear();
                        break;
                    };
                    let Some(target) = field(pair, "value").and_then(component_name) else {
                        arms.clear();
                        break;
                    };
                    arms.push((key, target));
                }
                if !arms.is_empty() {
                    let on = self.expr(index);
                    return m::Node::Branch(m::Branch {
                        on,
                        arms: arms
                            .into_iter()
                            .enumerate()
                            .map(|(index, (key, target))| m::Arm {
                                when: m::Match::Equals(key.into()),
                                children: vec![self.named_element(
                                    n,
                                    format!("{id}.{index}.0"),
                                    &target,
                                )],
                            })
                            .chain(std::iter::once(m::Arm {
                                when: m::Match::Otherwise,
                                children: Vec::new(),
                            }))
                            .collect(),
                        id,
                        location: self.file.loc(n),
                    });
                }
            }
        }
        self.named_element(n, id, name)
    }
    fn component_state_prop_expr(&self, open: Ast<'_>, key: &str) -> m::Expr {
        let mut value = m::Expr::Undefined;
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() == "jsx_attribute" {
                if first(attribute).is_some_and(|name| self.file.text(name) == key) {
                    value = children(attribute)
                        .get(1)
                        .map(|node| self.expr(*node))
                        .unwrap_or(m::Expr::Literal { value: true.into() });
                }
                continue;
            }
            let Some(object_node) = first(attribute)
                .filter(|node| node.kind() == "spread_element")
                .and_then(first)
            else {
                continue;
            };
            let object = if matches!(
                object_node.kind(),
                "identifier" | "shorthand_property_identifier"
            ) && let Some(slot) = self.slots.iter().find(|slot| {
                slot.kind == m::SlotKind::Prop
                    && slot.name.strip_prefix("...") == Some(self.file.text(object_node))
            }) {
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            } else {
                self.expr(object_node)
            };
            let key_expr = m::Expr::Literal { value: key.into() };
            let contains = m::Expr::Binary {
                operator: "in".into(),
                left: Box::new(key_expr.clone()),
                right: Box::new(object.clone()),
            };
            let selected = m::Expr::Index {
                object: Box::new(object),
                key: Box::new(key_expr),
            };
            value = m::Expr::Conditional {
                condition: Box::new(contains),
                consequent: Box::new(selected),
                alternate: Box::new(value),
            };
        }
        value
    }

    /// The open-state value a component-state root or sub-root provides to its parts: the
    /// controlled prop when present, otherwise the uncontrolled initial-state prop (or `false`
    /// when the rule declares no initial-state prop).
    fn component_state_open_expr(
        &self,
        rule: &ComponentStateRule,
        open: Ast<'_>,
        is_sub: bool,
    ) -> m::Expr {
        let Some(open_prop) = &rule.open_prop else {
            return m::Expr::Literal {
                value: false.into(),
            };
        };
        let controlled = self.component_state_prop_expr(open, open_prop);
        let default_prop = if is_sub {
            rule.sub_default_open_prop
                .as_deref()
                .or(rule.default_open_prop.as_deref())
        } else {
            rule.default_open_prop.as_deref()
        };
        let initial = match default_prop {
            Some(prop) => self.component_state_prop_expr(open, prop),
            None => m::Expr::Literal {
                value: false.into(),
            },
        };
        m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(controlled.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(initial),
            alternate: Box::new(controlled),
        }
    }

    /// The selected-value state a value-selected root provides to its parts: the controlled value
    /// prop when present, otherwise the uncontrolled initial-value prop, defaulting to `""`.
    fn component_state_value_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let Some(value_prop) = &rule.value_prop else {
            return m::Expr::Literal { value: "".into() };
        };
        let controlled = self.component_state_prop_expr(open, value_prop);
        let initial = match &rule.default_value_prop {
            Some(prop) => {
                let raw = self.component_state_prop_expr(open, prop);
                m::Expr::Conditional {
                    condition: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(raw.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                    consequent: Box::new(m::Expr::Literal { value: "".into() }),
                    alternate: Box::new(raw),
                }
            }
            None => m::Expr::Literal { value: "".into() },
        };
        m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(controlled.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(initial),
            alternate: Box::new(controlled),
        }
    }

    /// The active-state expression for an item wrapper or value-matched gated part comparing its
    /// own value prop against the enclosing root's selected value.
    fn component_state_item_open_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let root_value = m::Expr::Context {
            context: component_state_value_context(rule),
            path: vec![],
            default: None,
        };
        let Some(item_value_prop) = &rule.item_value_prop else {
            return root_value;
        };
        let raw_item_value = self.component_state_prop_expr(open, item_value_prop);
        if rule.item_value_auto_generated {
            let effective_item_value = m::Expr::Conditional {
                condition: Box::new(raw_item_value.clone()),
                consequent: Box::new(raw_item_value),
                alternate: Box::new(m::Expr::Opaque {
                    text: "auto-generated item value".into(),
                    reads: vec![],
                }),
            };
            m::Expr::Conditional {
                condition: Box::new(root_value.clone()),
                consequent: Box::new(m::Expr::Binary {
                    operator: "===".into(),
                    left: Box::new(effective_item_value),
                    right: Box::new(root_value),
                }),
                alternate: Box::new(m::Expr::Literal {
                    value: false.into(),
                }),
            }
        } else {
            m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(raw_item_value),
                right: Box::new(root_value),
            }
        }
    }

    /// What a boolean component-state root or sub-root provides to the parts beneath it. Rules
    /// with a modal prop provide a record so modal-gated parts can read both facts from the same
    /// provider.
    fn component_state_provided_expr(
        &self,
        rule: &ComponentStateRule,
        open: Ast<'_>,
        is_sub: bool,
    ) -> m::Expr {
        let open_expr = self.component_state_open_expr(rule, open, is_sub);
        let Some(modal_prop) = &rule.modal_prop else {
            return open_expr;
        };
        let modal = self.component_state_prop_expr(open, modal_prop);
        let modal_or_default = m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(modal.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(m::Expr::Literal { value: true.into() }),
            alternate: Box::new(modal),
        };
        m::Expr::Object {
            properties: BTreeMap::from([
                ("open".to_owned(), open_expr),
                ("modal".to_owned(), modal_or_default),
            ]),
        }
    }

    /// The presence condition of a state-gated part. A mounted-always override prop on the part
    /// itself wins over the provided state, and modal-gated parts additionally require the root's
    /// modal fact to hold.
    fn component_state_presence_expr(
        &self,
        rule: &ComponentStateRule,
        role: &str,
        open: Ast<'_>,
    ) -> m::Expr {
        let context = component_state_context(rule);
        let record = rule.modal_prop.is_some();
        let mut presence = if rule.gates_by_value() {
            if rule.item_scoped_roles.iter().any(|scoped| scoped == role) {
                if rule.parts.contains_key("item") {
                    m::Expr::Context {
                        context: context.clone(),
                        path: vec![],
                        default: None,
                    }
                } else {
                    self.component_state_item_open_expr(rule, open)
                }
            } else {
                m::Expr::Context {
                    context: component_state_value_context(rule),
                    path: vec![],
                    default: None,
                }
            }
        } else {
            m::Expr::Context {
                context: context.clone(),
                path: if record {
                    vec!["open".to_owned()]
                } else {
                    vec![]
                },
                default: None,
            }
        };
        if let Some(force_mount_prop) = &rule.force_mount_prop {
            let own = self.component_state_prop_expr(open, force_mount_prop);
            let forced = if rule
                .force_mount_inheriting_roles
                .iter()
                .any(|inheriting| inheriting == role)
            {
                let inherited = m::Expr::Context {
                    context: component_state_force_mount_context(rule),
                    path: vec![],
                    default: Some(Box::new(m::Expr::Undefined)),
                };
                m::Expr::Conditional {
                    condition: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(own.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                    consequent: Box::new(inherited),
                    alternate: Box::new(own),
                }
            } else {
                own
            };
            presence = m::Expr::Conditional {
                condition: Box::new(forced),
                consequent: Box::new(m::Expr::Literal { value: true.into() }),
                alternate: Box::new(presence),
            };
        }
        if record && rule.modal_parts.iter().any(|part| part == role) {
            let modal_read = m::Expr::Context {
                context,
                path: vec!["modal".to_owned()],
                default: None,
            };
            presence = m::Expr::Conditional {
                condition: Box::new(modal_read),
                consequent: Box::new(presence),
                alternate: Box::new(m::Expr::Literal {
                    value: false.into(),
                }),
            };
        }
        presence
    }

    fn transparent_children(&self, el: &m::Element) -> Vec<m::Node> {
        if !el.children.is_empty() {
            return el.children.clone();
        }
        let mut children = None;
        for source in &el.prop_sources {
            let fields = match source {
                m::Expr::Object { properties } => Some(properties),
                m::Expr::Record { fields, .. } => Some(fields),
                _ => None,
            };
            if let Some(value) = fields.and_then(|fields| fields.get("children")) {
                children = Some(value);
            }
        }
        if let Some(value) = el.props.get("children") {
            children = Some(value);
        }
        match children {
            None | Some(m::Expr::Undefined) => vec![],
            Some(m::Expr::Slot { slot, path }) if path.is_empty() => {
                vec![m::Node::Outlet(m::Outlet {
                    id: format!("{}.children", el.id),
                    slot: slot.clone(),
                    location: el.location.clone(),
                })]
            }
            _ => vec![m::Node::Element(el.clone())],
        }
    }

    /// Conditional presence of rule-pack component parts. The rule data names the module, the
    /// state props and the part exports; the semantics here are generic: the root provides its
    /// open or selected-value state, optional `item` and `subRoot` parts provide scoped open
    /// state. A forceMountProvider forwards its override without gating children. Parts the rule
    /// does not list fall through to ordinary external elements.
    fn component_state_node(
        &self,
        open: Ast<'_>,
        el: &m::Element,
        resolved_external: Option<(&str, &str)>,
    ) -> Option<m::Node> {
        let (module, export) = resolved_external
            .or_else(|| el.module.as_deref().map(|module| (module, el.tag.as_str())))?;
        let registry = self.registry?;
        let mut matched = None;
        for rule in component_state_rules() {
            if rule.module != module {
                continue;
            }
            let Some(role) = component_state_part(rule, export) else {
                continue;
            };
            if !registry.component_state_rule_applies(&self.file.path, rule) {
                continue;
            }
            matched = Some((rule, role.to_owned()));
            break;
        }
        let (rule, role) = matched?;
        let location = first(open)
            .map(|name| self.file.loc(name))
            .unwrap_or_else(|| self.file.loc(open));
        if role == "host" {
            let host = rule.default_host.as_deref()?;
            if rule.host_override_props.is_empty() {
                return None;
            }
            return Some(m::Node::Fragment(m::Fragment {
                id: format!("{}.default-host", el.id),
                provides: Some(m::ProvidedValue {
                    context: format!("default-host:{host}:{}", rule.id),
                    value: m::Expr::Object {
                        properties: rule
                            .host_override_props
                            .iter()
                            .map(|key| (key.clone(), self.component_state_prop_expr(open, key)))
                            .collect(),
                    },
                }),
                children: vec![m::Node::Element(el.clone())],
                location,
            }));
        }
        let selection = |part: &str, value, children| {
            m::Node::Fragment(m::Fragment {
                id: format!("{}.selection-{part}", el.id),
                provides: Some(m::ProvidedValue {
                    context: format!("selection:{part}:{}", rule.id),
                    value,
                }),
                children,
                location: location.clone(),
            })
        };
        if matches!(
            role.as_str(),
            "selectionItem" | "selectionDisplay" | "selectionLabel"
        ) {
            let value = if role == "selectionItem" {
                self.component_state_prop_expr(open, rule.item_value_prop.as_deref()?)
            } else {
                m::Expr::Undefined
            };
            return Some(selection(&role, value, vec![m::Node::Element(el.clone())]));
        }
        if role == "root" {
            let (context, value, suffix) = if rule.gates_by_value() {
                (
                    component_state_value_context(rule),
                    self.component_state_value_expr(rule, open),
                    "value-state",
                )
            } else {
                (
                    component_state_context(rule),
                    self.component_state_provided_expr(rule, open, false),
                    "open-state",
                )
            };
            let children = if rule.root_renders_element {
                vec![m::Node::Element(el.clone())]
            } else {
                self.transparent_children(el)
            };
            let children = if rule.parts.contains_key("selectionDisplay") {
                vec![selection(
                    "root",
                    self.component_state_value_expr(rule, open),
                    children,
                )]
            } else {
                children
            };
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue { context, value }),
                id: format!("{}.{suffix}", el.id),
                children,
                location,
            }));
        }
        if role == "subRoot" {
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_context(rule),
                    value: self.component_state_provided_expr(rule, open, true),
                }),
                id: format!("{}.open-state", el.id),
                children: self.transparent_children(el),
                location,
            }));
        }
        if role == "item" {
            let children = if rule.item_renders_element {
                vec![m::Node::Element(el.clone())]
            } else {
                self.transparent_children(el)
            };
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_context(rule),
                    value: self.component_state_item_open_expr(rule, open),
                }),
                id: format!("{}.item-state", el.id),
                children,
                location,
            }));
        }
        if role == "forceMountProvider" {
            let prop = rule.force_mount_prop.as_deref()?;
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_force_mount_context(rule),
                    value: self.component_state_prop_expr(open, prop),
                }),
                id: format!("{}.force-mount-state", el.id),
                children: self.transparent_children(el),
                location,
            }));
        }
        let branch = m::Node::Branch(m::Branch {
            id: format!("{}.open", el.id),
            on: self.component_state_presence_expr(rule, &role, open),
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![m::Node::Element(el.clone())],
                },
                m::Arm {
                    when: m::Match::Truthy(false),
                    children: vec![],
                },
            ],
            location: location.clone(),
        });
        // Parts beneath a portal can inherit its mounted-always override, so the portal provides
        // its own value to its subtree before the presence gate applies.
        if role == "portal"
            && let Some(force_mount_prop) = &rule.force_mount_prop
            && !rule.force_mount_inheriting_roles.is_empty()
        {
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_force_mount_context(rule),
                    value: self.component_state_prop_expr(open, force_mount_prop),
                }),
                id: format!("{}.force-mount-state", el.id),
                children: vec![branch],
                location,
            }));
        }
        if role == "popup" && rule.parts.contains_key("selectionDisplay") {
            return Some(selection("options", m::Expr::Undefined, vec![branch]));
        }
        Some(branch)
    }

    fn named_element(&mut self, n: Ast<'_>, id: String, name: &str) -> m::Node {
        let open = tag(n);
        let resolved_name =
            if name.starts_with(char::is_uppercase) && self.component(name).is_none() {
                self.constants
                    .get(name)
                    .and_then(|value| value.as_str())
                    .unwrap_or(name)
            } else {
                name
            };
        let resolved_name = resolved_name.to_owned();
        let name = resolved_name.as_str();
        let component = self.component(name);
        let binding = self.file.bindings.get(name);
        // This primitive's public default host is a button. Its render override replaces that
        // host; keep a polymorphic or unknown override explicit instead of assigning it a tag.
        if binding
            .is_some_and(|(module, symbol)| module == "@base-ui/react/button" && symbol == "Button")
        {
            let mut render = None;
            for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
                if attribute.kind() == "jsx_attribute" {
                    if first(attribute).is_some_and(|v| self.file.text(v) == "render") {
                        render = Some(
                            children(attribute)
                                .get(1)
                                .map(|v| self.expr(*v))
                                .unwrap_or(m::Expr::Literal { value: true.into() }),
                        );
                    }
                } else if let Some(value) = first(attribute)
                    .filter(|n| n.kind() == "spread_element")
                    .and_then(first)
                {
                    let wanted = format!("...{}", self.file.text(value));
                    let Some(slot) = self.slots.iter().find(|s| s.name == wanted) else {
                        return self.placeholder(n, id, "Unknown primitive render override");
                    };
                    render = Some(m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: vec!["render".into()],
                    });
                }
            }
            if let Some(on) = render {
                return m::Node::Branch(m::Branch {
                    on,
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![self.placeholder(
                                n,
                                format!("{id}.0.0"),
                                "Polymorphic control render override",
                            )],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![self.named_element(n, format!("{id}.1.0"), "button")],
                        },
                    ],
                    id,
                    location: self.file.loc(n),
                });
            }
            return self.named_element(n, id, "button");
        }
        let router = binding
            .filter(|(module, _)| matches!(module.as_str(), "react-router" | "react-router-dom"))
            .map(|(_, symbol)| symbol.as_str());
        let location = self.file.loc(n);
        if router == Some("Route")
            && let Some(route) = attr(self.file, open, "path")
                .and_then(|n| literal(self.file, n))
                .and_then(|v| v.as_str().map(str::to_owned))
                .filter(|s| s.starts_with('/'))
            && let Some(target) = attr(self.file, open, "element")
                .and_then(|v| self.file.name(tag(unwrap_expr(v)), "name"))
            && let Some(component) = self.component(target)
        {
            if self
                .model
                .screens
                .iter()
                .any(|s| s.route.as_ref() == Some(&route))
            {
                self.model.diagnostics.push(m::Diagnostic {
                    code: "duplicate-route".into(),
                    message: route,
                    location: Some(location.clone()),
                })
            } else {
                self.model.screens.push(m::Screen {
                    route_template: None,
                    id: format!("route:{route}"),
                    name: target.into(),
                    route: Some(route),
                    component,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location: location.clone(),
                });
            }
        } else if router == Some("Route") {
            self.model.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: "Route requires a literal absolute path and a statically resolved element component".into(),
                location: Some(location.clone()),
            });
        }
        if binding.is_some_and(|(module, export)| {
            module == "react" && matches!(export.as_str(), "Suspense" | "Fragment")
        }) {
            return m::Node::Fragment(m::Fragment {
                provides: None,
                children: self.child_nodes(n, &id),
                id,
                location,
            });
        }
        let next_link =
            binding.is_some_and(|(module, symbol)| module == "next/link" && symbol == "default");
        if name == "a" || next_link || matches!(router, Some("Link" | "NavLink")) {
            let key = if name == "a" || next_link {
                "href"
            } else {
                "to"
            };
            if let Some(v) = attr(self.file, open, key) {
                let expr = self.expr(v);
                let to = if let m::Expr::Literal { value } = &expr
                    && let Some(route) = value
                        .as_str()
                        .filter(|s| s.starts_with('/') && !s.starts_with("//"))
                {
                    m::EdgeTarget::Route {
                        route: route.into(),
                    }
                } else {
                    m::EdgeTarget::Opaque { expr }
                };
                self.model.edges.push(m::Edge {
                    id: format!("{id}:link"),
                    from: id.clone(),
                    kind: m::EdgeKind::Link,
                    to,
                    origin: m::Origin::Syntax,
                    location: location.clone(),
                });
            }
        }
        if let Some(table_name) = name.strip_suffix(".FlexRender")
            && !table_name.is_empty()
            && table_name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            && let Some(table_expr) = self.named_read(table_name)
        {
            let render_value = attr(self.file, open, "cell")
                .map(|node| ("cell", node))
                .or_else(|| attr(self.file, open, "header").map(|node| ("header", node)));
            if let Some((kind, value_node)) = render_value {
                let value = self.expr(value_node);
                let template_key = if kind == "cell" {
                    "cellNode"
                } else {
                    "headerNode"
                };
                let callee = Self::append_static_key(value.clone(), template_key.into());
                let mut argument = BTreeMap::new();
                argument.insert(kind.into(), value.clone());
                if kind == "cell" {
                    argument.insert("row".into(), Self::append_static_key(value, "row".into()));
                }
                argument.insert("table".into(), table_expr);
                return m::Node::Invoke(m::Invoke {
                    id,
                    callee,
                    arguments: vec![m::Expr::Object {
                        properties: argument,
                    }],
                    location,
                });
            }
            return self.placeholder(n, id, "Missing table render input");
        }
        let forwards_slot = name.ends_with(".Provider");
        if forwards_slot || self.is_react_context(name) {
            let context_name = name.strip_suffix(".Provider").unwrap_or(name);
            let provides = self
                .is_react_context(context_name)
                .then(|| super::provider::identity(self.files, self.file, context_name))
                .flatten()
                .map(|context| {
                    let mut value = m::Expr::Opaque {
                        text: "provider value".into(),
                        reads: vec![],
                    };
                    for attribute in children(open) {
                        if attribute.kind() == "jsx_expression" {
                            value = m::Expr::Opaque {
                                text: self.file.text(attribute).into(),
                                reads: vec![],
                            };
                        } else if attribute.kind() == "jsx_attribute"
                            && first(attribute).is_some_and(|k| self.file.text(k) == "value")
                            && let Some(node) = children(attribute).get(1).copied()
                        {
                            value = self.expr(if node.kind() == "jsx_expression" {
                                first(node).unwrap_or(node)
                            } else {
                                node
                            });
                        }
                    }
                    m::ProvidedValue { context, value }
                });
            let mut children = self.child_nodes(n, &id);
            if forwards_slot
                && children.is_empty()
                && let Some(slot) = self
                    .slots
                    .iter()
                    .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == "children")
            {
                children.push(m::Node::Outlet(m::Outlet {
                    id: format!("{id}.children"),
                    slot: slot.id.clone(),
                    location: location.clone(),
                }));
            }
            return m::Node::Fragment(m::Fragment {
                provides,
                children,
                id,
                location,
            });
        }
        let shadowed = self.named_read(name).is_some();
        let compiler_external = if component.is_none() && !shadowed {
            field(open, "name")
                .map(|node| node.start_byte() as u32)
                .and_then(|start| self.file.compiler_jsx_symbols.get(&start))
                .map(|resolved| (resolved.module.clone(), resolved.symbol.clone()))
        } else {
            None
        };
        let alias = if component.is_none()
            && name.starts_with(char::is_uppercase)
            && !shadowed
            && binding.is_none_or(|(module, _)| self.files.contains_key(module))
        {
            external_wrapper(self.files, self.file, name, 0).filter(|(_, export)| export != "*")
        } else {
            None
        };
        let resolved_external = if component.is_some() || shadowed {
            None
        } else if let Some((module, symbol)) = compiler_external {
            Some((module, symbol, m::Origin::Compiler))
        } else {
            binding
                .filter(|(module, _)| {
                    !module.starts_with('.')
                        && !module.starts_with('/')
                        && !module.starts_with("@/")
                        && !self.files.contains_key(module)
                })
                .map(|(module, export)| (module.clone(), export.clone(), m::Origin::Syntax))
                .or_else(|| {
                    alias
                        .as_ref()
                        .map(|(module, export)| (module.clone(), export.clone(), m::Origin::Syntax))
                })
        };
        let route_outlet_match = resolved_external
            .as_ref()
            .and_then(|(module, symbol, origin)| {
                crate::route_outlets::match_default(module, symbol)
                    .map(|rule| (rule, module.clone(), symbol.clone(), *origin))
            });
        let mut el = m::Element {
            prop_sources: vec![],
            id: id.clone(),
            tag: if route_outlet_match.is_some() {
                name.into()
            } else {
                alias
                    .as_ref()
                    .map_or_else(|| name.into(), |(_, export)| export.clone())
            },
            role: route_outlet_match
                .as_ref()
                .map(|_| m::ElementRole::RouteOutlet),
            role_provenance: route_outlet_match
                .as_ref()
                .map(|(rule, module, symbol, origin)| {
                    Box::new(m::ElementRoleProvenance {
                        origin: *origin,
                        rule: Some(rule.id.clone()),
                        module: Some(module.clone()),
                        symbol: Some(symbol.clone()),
                    })
                }),
            module: route_outlet_match
                .as_ref()
                .map(|(_, module, _, _)| module.clone())
                .or_else(|| alias.map(|(module, _)| module))
                .or_else(|| {
                    binding
                        .filter(|(module, _)| {
                            !module.starts_with('.') && !self.files.contains_key(module)
                        })
                        .map(|(module, _)| module.clone())
                }),
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        };
        let package_callee = if el.role != Some(m::ElementRole::RouteOutlet)
            && name.starts_with(char::is_uppercase)
            && component.is_none()
            && !name.contains('.')
        {
            field(open, "name")
                .filter(|name_node| name_node.kind() == "identifier")
                .and_then(|name_node| {
                    symbol(self.files, self.file, name).and_then(|(target, _)| {
                        (target.path.contains("node_modules/")
                            && matches!(target.path.rsplit('.').next(), Some("mjs" | "js")))
                        .then(|| self.pure_expression_lazy(name_node))
                        .flatten()
                    })
                })
        } else {
            None
        };
        if name.starts_with(char::is_uppercase)
            && component.is_none()
            && el.module.is_none()
            && package_callee.is_none()
        {
            return self.placeholder(n, id, "Unresolved component");
        }
        let mut prop_sources = Vec::new();
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() != "jsx_attribute" {
                let spread = first(attribute).filter(|n| n.kind() == "spread_element");
                let object = spread
                    .and_then(first)
                    .and_then(|value| self.static_value(value))
                    .and_then(|value| value.as_object().cloned());
                if let Some(object) = object {
                    for key in object.keys() {
                        if let Some(target) = &component
                            && !self.signatures[target].iter().any(|s| {
                                s.kind == m::SlotKind::Prop
                                    && (s.name == *key || s.name.starts_with("..."))
                            })
                        {
                            if self.ignores_declared_prop(target, key) {
                                continue;
                            }
                            return self.placeholder(n, id, "Unsupported component prop");
                        }
                    }
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Literal {
                        value: serde_json::Value::Object(object),
                    });
                    continue;
                }
                if let Some(value) = spread
                    .and_then(first)
                    .filter(|value| value.kind() == "identifier")
                {
                    let wanted = format!("...{}", self.file.text(value));
                    if let Some(slot) = self.slots.iter().find(|s| s.name == wanted) {
                        flush_ordered_props(&mut el.props, &mut prop_sources);
                        let base = m::Expr::Slot {
                            slot: slot.id.clone(),
                            path: vec![],
                        };
                        let child = self
                            .slots
                            .iter()
                            .find(|s| s.name == "children" && s.location == slot.location)
                            .filter(|_| {
                                component.as_ref().is_none_or(|target| {
                                    self.signatures[target].iter().any(|prop| {
                                        prop.kind == m::SlotKind::Prop
                                            && (prop.name == "children"
                                                || prop.name.starts_with("..."))
                                    })
                                })
                            })
                            .map(|child| {
                                (
                                    "children".to_owned(),
                                    m::Expr::Slot {
                                        slot: child.id.clone(),
                                        path: vec![],
                                    },
                                )
                            });
                        prop_sources.push(if let Some((key, value)) = child {
                            m::Expr::Record {
                                base: Some(Box::new(base)),
                                fields: BTreeMap::from([(key, value)]),
                            }
                        } else {
                            base
                        });
                        continue;
                    }
                    if Some(self.file.text(value)) == self.props_object {
                        let mut fields = BTreeMap::new();
                        for slot in self
                            .slots
                            .iter()
                            .filter(|slot| slot.kind == m::SlotKind::Prop)
                        {
                            let accepted = component.as_ref().is_none_or(|target| {
                                self.signatures[target].iter().any(|target_slot| {
                                    target_slot.kind == m::SlotKind::Prop
                                        && (*target_slot.name == *slot.name
                                            || target_slot.name.starts_with("..."))
                                })
                            });
                            if accepted {
                                fields.insert(
                                    slot.name.clone(),
                                    m::Expr::Slot {
                                        slot: slot.id.clone(),
                                        path: vec![],
                                    },
                                );
                            }
                        }
                        flush_ordered_props(&mut el.props, &mut prop_sources);
                        prop_sources.push(m::Expr::Object {
                            properties: fields.into_iter().collect(),
                        });
                        continue;
                    }
                }
                if let Some(target) = component.as_deref()
                    && let Some(props) = spread
                        .and_then(first)
                        .and_then(|usage| self.forwarded_record(usage, target))
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Object { properties: props });
                    continue;
                }
                // Closed arms contribute only their own keys, in source order. An unknown arm
                // stays an unresolved record. A same-block const of that shape is included.
                // Authored children are collected after attributes.
                if let Some(target) = component.as_deref()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(outcome) = self.conditional_object_spread(usage, target)
                {
                    match outcome {
                        Ok(expr) => {
                            flush_ordered_props(&mut el.props, &mut prop_sources);
                            prop_sources.push(expr);
                            continue;
                        }
                        Err(()) => return self.placeholder(n, id, "Unsupported component prop"),
                    }
                }
                // A known slot can supply an object without the object keys being known at
                // extraction. Keep the position of the spread relative to named attributes.
                if component.is_some()
                    && let Some(usage) = spread.and_then(first).filter(|n| n.kind() == "identifier")
                    && let Some(slot) = self.slots.iter().find(|s| {
                        s.name == self.file.text(usage) && s.kind == m::SlotKind::External
                    })
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: Vec::new(),
                    });
                    continue;
                }
                // JSX body children override any children key in the spread. External
                // component implementations stay opaque, but their authored subtree is
                // still model evidence, just as it is for known attributes on this tag.
                if el.module.is_some()
                    && n.kind() == "jsx_element"
                    && children(n).iter().any(|c| {
                        matches!(
                            c.kind(),
                            "jsx_element" | "jsx_self_closing_element" | "jsx_expression"
                        ) || c.kind() == "jsx_text" && !self.file.text(*c).trim().is_empty()
                    })
                {
                    self.model.diagnostics.push(m::Diagnostic {
                        code: "unresolved-external-props".into(),
                        message: self.file.text(attribute).into(),
                        location: Some(self.file.loc(attribute)),
                    });
                    continue;
                }
                if component.is_none()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(expr) = self.conditional_spread_expr(usage)
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(expr);
                    continue;
                }
                if component.is_none()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(fields) = self.typed_spread_fields(usage)
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Object {
                        properties: fields.into_iter().collect(),
                    });
                    continue;
                }
                return self.placeholder(n, id, "Unsupported spread attributes");
            }
            let parts = children(attribute);
            let Some(k) = parts.first() else { continue };
            let key = self.file.text(*k);
            // React keys identify list instances; they are metadata rather than component inputs.
            if key == "key" {
                continue;
            }
            if let Some(target) = &component
                && !self.signatures[target].iter().any(|s| {
                    s.kind == m::SlotKind::Prop && (s.name == key || s.name.starts_with("..."))
                })
            {
                if self.ignores_declared_prop(target, key) {
                    continue;
                }
                return self.placeholder(n, id, "Unsupported component prop");
            }
            if key == "className"
                && let Some(value) = parts.get(1)
            {
                el.props.insert(key.into(), self.class_input(*value));
                if component.is_some() {
                    continue;
                }
            }
            if component.is_none() && matches!(key, "className" | "style") {
                if key == "className"
                    && let Some(value) = parts.get(1)
                    && self.modules.apply(self.file, *value, &mut el)
                {
                    continue;
                }
                if key == "style"
                    && let Some(value) = parts.get(1)
                {
                    el.props.insert(key.into(), self.expr(unwrap_expr(*value)));
                }
                style::attribute(self.file, attribute, self.stylesheet_needs_build, &mut el);
                continue;
            }
            let expr = parts
                .get(1)
                .map(|value| {
                    let value = unwrap_expr(*value);
                    if component.is_some() && !key.starts_with("on") {
                        if let Some(input) =
                            self.jsx_prop_template(value, format!("{id}.prop.{key}"))
                        {
                            return input;
                        }
                        if let Some(input) = self.callback_input(value, &format!("{id}.prop.{key}"))
                        {
                            return input;
                        }
                    }
                    self.expr(value)
                })
                .unwrap_or(m::Expr::Literal { value: true.into() });
            el.props.insert(key.into(), expr);
        }
        let class_text = attr(self.file, open, "className").map_or_else(
            || Some(String::new()),
            |value| match self.expr(value) {
                m::Expr::Literal { value } => value.as_str().map(str::to_owned),
                _ => None,
            },
        );
        if name.starts_with(char::is_lowercase) {
            let sheets: Vec<&style::built::Sheet<'_>> = if let Some(sheet) = self.built {
                vec![sheet]
            } else {
                self.sources.iter().collect()
            };
            for sheet in &sheets {
                sheet.apply_classes(
                    self.file,
                    open,
                    &mut el,
                    class_text.as_deref(),
                    self.model.built_css_cascade.as_mut(),
                );
            }
            self.mark_stylesheet_needs_build(&mut el);
            if class_text.is_some()
                && let Some(attribute) = attr(self.file, open, "className")
                && !attribute.is_error()
            {
                let source = self.file.loc(attribute.parent().unwrap_or(attribute));
                el.unresolved_style.retain(|item| {
                    !(item.syntax == m::StyleSyntax::Class && item.location == source)
                });
            }
        }
        // Inline declarations have higher precedence regardless of JSX attribute order.
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
        let authored_children = self.child_nodes(n, &id);
        el.children = authored_children;
        if let Some(callee) = package_callee {
            if !prop_sources.is_empty() {
                return self.placeholder(n, id, "Unsupported package component prop spread");
            }
            let mut properties = el.props;
            let children = el.children;
            if !children.is_empty() {
                let value = if children.len() == 1 {
                    let mut children = children;
                    m::Expr::NodeValue {
                        node: Box::new(children.remove(0)),
                    }
                } else {
                    m::Expr::Array {
                        items: children
                            .into_iter()
                            .map(|child| m::Expr::NodeValue {
                                node: Box::new(child),
                            })
                            .collect(),
                    }
                };
                properties.insert("children".into(), value);
            }
            return m::Node::Invoke(m::Invoke {
                id,
                callee,
                arguments: vec![m::Expr::Object { properties }],
                location,
            });
        }
        if let Some(component) = component {
            m::Node::Instance(m::Instance {
                prop_sources,
                id,
                component,
                props: el.props,
                children: el.children,
                location,
            })
        } else {
            el.prop_sources = prop_sources;
            let resolved_external = resolved_external
                .as_ref()
                .map(|(module, symbol, _)| (module.as_str(), symbol.as_str()));
            self.component_state_node(open, &el, resolved_external)
                .unwrap_or(m::Node::Element(el))
        }
    }
}

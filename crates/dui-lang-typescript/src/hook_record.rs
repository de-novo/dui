//! Initial primitive React state returned by a source-resolved custom hook.
//! Only the state's value is observable here. Effects, setters, and inputs are not run.
use super::{
    component_body::{contains_return, return_expression},
    render,
    symbols::{Files, binding_names, literal, symbol},
};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(super) fn initial(
    files: &Files,
    file: &File,
    owner: Ast<'_>,
    call: Ast<'_>,
    component_id: &str,
    slots: &[m::Slot],
) -> Option<m::Expr> {
    let callee = field(call, "function")?;
    let name = file.text(callee);
    if callee.kind() != "identifier"
        || !name.strip_prefix("use")?.starts_with(char::is_uppercase)
        || shadowed(file, owner, name)
    {
        return None;
    }
    let (target, export) = symbol(files, file, name)?;
    let function = target.declarations().into_iter().find(|decl| {
        decl.kind() == "function_declaration" && target.name(*decl, "name") == Some(export)
    })?;
    if function.child(0).is_some_and(|node| node.kind() == "async") {
        return None;
    }
    let statements = children(field(function, "body")?);
    let (last, setup) = statements.split_last()?;
    let record = return_expression(*last)?;
    if record.kind() != "object" || setup.iter().copied().any(contains_return) {
        return None;
    }

    let mut states = BTreeMap::new();
    for statement in setup {
        if statement.kind() == "lexical_declaration"
            && statement
                .child(0)
                .is_some_and(|token| token.kind() == "const")
        {
            for declaration in children(*statement) {
                if let Some((name, value)) = state_value(target, function, declaration) {
                    states.insert(name, value);
                }
            }
        }
    }
    if states.is_empty() {
        return None;
    }
    let input_values = hook_input_values(file, call, target, function, component_id, slots);
    let mut fields = BTreeMap::new();
    for property in children(record) {
        let (key, value) = match property.kind() {
            "shorthand_property_identifier" => (target.text(property).to_owned(), property),
            "pair" => (
                render::object_key(target, field(property, "key")?)?,
                unwrap_expr(field(property, "value")?),
            ),
            // A spread or computed field can replace any previous field.
            _ => return None,
        };
        let local = matches!(value.kind(), "identifier" | "shorthand_property_identifier")
            .then(|| target.text(value));
        if let Some(value) = local.and_then(|name| states.get(name)) {
            fields.insert(
                key,
                m::Expr::Literal {
                    value: value.clone(),
                },
            );
        } else if let Some(value) = local.and_then(|name| input_values.get(name)) {
            fields.insert(key, value.clone());
        } else {
            fields.remove(&key);
        }
    }
    (!fields.is_empty()).then_some(m::Expr::Record { base: None, fields })
}

fn parameter_name<'a>(file: &'a File, function: Ast<'a>, index: usize) -> Option<&'a str> {
    let parameter = children(field(function, "parameters")?)
        .into_iter()
        .nth(index)?;
    match parameter.kind() {
        "identifier" => Some(file.text(parameter)),
        "required_parameter" | "optional_parameter" => file
            .name(parameter, "pattern")
            .or_else(|| file.name(parameter, "name")),
        _ => None,
    }
}

fn slot_read(file: &File, slots: &[m::Slot], component_id: &str, node: Ast<'_>) -> Option<m::Expr> {
    let node = unwrap_expr(node);
    if let Some(value) = literal(file, node) {
        return Some(m::Expr::Literal { value });
    }
    let mut parts = Vec::new();
    let mut current = node;
    while matches!(current.kind(), "member_expression" | "subscript_expression") {
        if current.kind() != "member_expression" {
            return None;
        }
        parts.push(file.name(current, "property")?.to_owned());
        current = unwrap_expr(field(current, "object")?);
    }
    if !matches!(
        current.kind(),
        "identifier" | "shorthand_property_identifier"
    ) {
        return None;
    }
    let root = file.text(current);
    if !slots.iter().any(|slot| slot.name == root) {
        return None;
    }
    parts.reverse();
    Some(m::Expr::Slot {
        slot: format!("{component_id}.{root}"),
        path: parts,
    })
}

/// Read closed object-literal hook inputs as dataflow, not as executed code. Only direct
/// references to already declared slots of the calling component are evidence.
fn hook_input_values(
    file: &File,
    call: Ast<'_>,
    target: &File,
    function: Ast<'_>,
    component_id: &str,
    slots: &[m::Slot],
) -> BTreeMap<String, m::Expr> {
    let Some(input) = parameter_name(target, function, 0) else {
        return BTreeMap::new();
    };
    let arguments: BTreeMap<String, m::Expr> = object_argument(file, call)
        .into_iter()
        .filter_map(|(key, value)| Some((key, slot_read(file, slots, component_id, value)?)))
        .collect();
    if arguments.is_empty() {
        return BTreeMap::new();
    }
    destructured_names(target, function, input)
        .into_iter()
        .filter_map(|(key, local)| Some((local, arguments.get(&key)?.clone())))
        .collect()
}

/// The properties of a call's only argument when that is an object literal.
fn object_argument<'a>(file: &File, call: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    let args = children(field(call, "arguments").unwrap_or(call));
    let [argument] = args.as_slice() else {
        return Vec::new();
    };
    let argument = unwrap_expr(*argument);
    if argument.kind() != "object" {
        return Vec::new();
    }
    children(argument)
        .into_iter()
        .filter_map(|property| match property.kind() {
            "shorthand_property_identifier" => Some((file.text(property).to_owned(), property)),
            "pair" => Some((
                crate::render::object_key(file, field(property, "key")?)?,
                unwrap_expr(field(property, "value")?),
            )),
            _ => None,
        })
        .collect()
}

/// The key and local name of every binding in the customary first hook statement destructure
/// (`const { a, b: c } = input`). It is lexical dataflow; later reassignment or nested
/// patterns stay unsupported.
fn destructured_names(file: &File, function: Ast<'_>, input: &str) -> Vec<(String, String)> {
    let is_input = |value: Ast<'_>| value.kind() == "identifier" && file.text(value) == input;
    children(field(function, "body").unwrap_or(function))
        .into_iter()
        .filter(|statement| {
            matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            )
        })
        .flat_map(children)
        .filter(|declarator| {
            declarator.kind() == "variable_declarator"
                && field(*declarator, "value")
                    .map(unwrap_expr)
                    .is_some_and(is_input)
        })
        .filter_map(|declarator| field(declarator, "name"))
        .filter(|pattern| pattern.kind() == "object_pattern")
        .flat_map(children)
        .filter_map(|binding| destructured_name(file, binding))
        .collect()
}

fn destructured_name(file: &File, binding: Ast<'_>) -> Option<(String, String)> {
    match binding.kind() {
        "shorthand_property_identifier_pattern" => {
            let name = file.text(binding);
            Some((name.to_owned(), name.to_owned()))
        }
        "pair_pattern" => {
            let key = crate::render::object_key(file, field(binding, "key")?)?;
            let value = field(binding, "value")?;
            matches!(
                value.kind(),
                "identifier" | "shorthand_property_identifier_pattern"
            )
            .then(|| (key, file.text(value).to_owned()))
        }
        _ => None,
    }
}

fn state_value<'a>(
    file: &'a File,
    owner: Ast<'_>,
    declaration: Ast<'_>,
) -> Option<(&'a str, serde_json::Value)> {
    let pattern = field(declaration, "name")?;
    let first_state = pattern.child(1)?;
    if pattern.kind() != "array_pattern" || first_state.kind() != "identifier" {
        return None;
    }
    let call = unwrap_expr(field(declaration, "value")?);
    let callee = field(call, "function")?;
    let (binding, member) = match callee.kind() {
        "identifier" => (file.text(callee), None),
        "member_expression" => (file.name(callee, "object")?, file.name(callee, "property")),
        _ => return None,
    };
    let (module, export) = file.bindings.get(binding)?;
    let use_state = match member {
        None => export == "useState",
        Some(property) => property == "useState" && matches!(export.as_str(), "default" | "*"),
    };
    if module != "react" || !use_state || shadowed(file, owner, binding) {
        return None;
    }
    let args = children(field(call, "arguments")?);
    let [arg] = args.as_slice() else {
        return None;
    };
    let value = literal(file, *arg).or_else(|| {
        (arg.kind() == "object" && children(*arg).is_empty()).then_some(serde_json::json!({}))
    })?;
    Some((file.text(first_state), value))
}

// Both lookups start at module scope; withhold the preview if a local binding could take precedence.
pub(crate) fn shadowed(file: &File, owner: Ast<'_>, name: &str) -> bool {
    fn body_binds(file: &File, node: Ast<'_>, name: &str) -> bool {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                file.name(node, "name") == Some(name)
            }
            "function_expression"
            | "generator_function"
            | "arrow_function"
            | "method_definition" => false,
            "variable_declarator" => binding_names(file, field(node, "name")).contains(name),
            _ => children(node)
                .into_iter()
                .any(|child| body_binds(file, child, name)),
        }
    }
    binding_names(
        file,
        field(owner, "parameters").or_else(|| field(owner, "parameter")),
    )
    .contains(name)
        || field(owner, "body").is_some_and(|body| body_binds(file, body, name))
}

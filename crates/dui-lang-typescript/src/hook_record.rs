//! Initial primitive React state returned by a source-resolved custom hook.
//! Only the state's value is observable here. Effects, setters, and inputs are not run.
use super::{
    Ast, File, Files, binding_names, children, contains_return, field, literal, m, render,
    return_expression, symbol, unwrap_expr,
};
use std::collections::BTreeMap;

pub(super) fn initial(
    files: &Files,
    file: &File,
    owner: Ast<'_>,
    call: Ast<'_>,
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
        } else {
            fields.remove(&key);
        }
    }
    (!fields.is_empty()).then_some(m::Expr::Record { base: None, fields })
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

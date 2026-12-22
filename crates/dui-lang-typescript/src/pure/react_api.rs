//! Owns recognizing React's own exports by their import binding.

use crate::syntax::{File, field, unwrap_expr};
use tree_sitter::Node as Ast;

pub(crate) fn react_hook_call(file: &File, node: Ast<'_>, names: &[&str]) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(node, "function") else {
        return false;
    };
    if function.kind() == "identifier" {
        return file
            .bindings
            .get(file.text(function))
            .is_some_and(|(module, export)| module == "react" && names.contains(&export.as_str()));
    }
    function.kind() == "member_expression"
        && file
            .name(function, "property")
            .is_some_and(|property| names.contains(&property))
        && field(function, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
}

/// Binding-based React API recognition. A local lexical binding with the same spelling is
/// checked by the caller; this helper only proves that an otherwise free name is the framework import.
pub(super) fn react_api(
    file: &File,
    function: Ast<'_>,
    names: &[&str],
) -> Option<(String, String)> {
    if function.kind() == "identifier" {
        let local = file.text(function).to_owned();
        let (module, export) = file.bindings.get(&local)?;
        if names.contains(&export.as_str())
            && matches!(
                module.as_str(),
                "react" | "react/jsx-runtime" | "react/jsx-dev-runtime"
            )
        {
            return Some((local, export.clone()));
        }
        return None;
    }
    if function.kind() != "member_expression" {
        return None;
    }
    let property = file.name(function, "property")?;
    if !names.contains(&property) {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" {
        return None;
    }
    let local = file.text(object).to_owned();
    let (module, export) = file.bindings.get(&local)?;
    (module == "react" && matches!(export.as_str(), "default" | "*"))
        .then(|| (local, property.to_owned()))
}
